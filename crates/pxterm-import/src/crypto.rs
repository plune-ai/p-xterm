//! MobaXterm password schemes (read-only, for migration).
//!
//! Two schemes:
//!
//! 1. **Nibble cipher** (no master password set), a.k.a. `MobaXtermCrypto`:
//!    a 16-char key is crafted from machine and connection identity, then each
//!    plaintext byte becomes two nibbles — LOW first, then HIGH; each nibble is
//!    emitted as the key char at that index and the key is rotated right by one
//!    after every nibble. Noise chars (base64-alphabet chars not present in the
//!    key) are interleaved for obfuscation and simply filtered out on
//!    decryption.
//!
//! 2. **AES-256-CFB8** (master password set), a.k.a. `MobaXtermCryptoSafe`:
//!    `key = SHA512(master)[0..32]`,
//!    `IV = AES-256-ECB(key).encrypt(0x00 × 16)` — a fixed IV, which is a
//!    known MobaXterm weakness we do not inherit, we only read it;
//!    ciphertext = base64(AES-256-CFB8(key, IV).encrypt(plaintext)).
//!    Newer MobaXterm versions prefix such entries with `_@` in the INI file.
//!
//! CFB8 is a simple shift-register construction; it is implemented here in
//! ~20 lines on top of the RustCrypto `aes` block cipher.

use aes::Aes256;
use aes::cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use encoding_rs::WINDOWS_1252;
use sha2::{Digest, Sha512};
use std::fmt;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum CryptoError {
    /// Odd number of significant nibbles in the nibble cipher.
    OddLength,
    /// Base64 decoding failed (master-password scheme).
    InvalidBase64,
    /// Entry uses the master-password scheme (`_@` prefix) but no master
    /// password was provided.
    MasterPasswordRequired,
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OddLength => write!(
                f,
                "odd number of nibbles in ciphertext (entry may be \
                 AES-encrypted with a master password, or written under a \
                 different machine identity)"
            ),
            Self::InvalidBase64 => write!(f, "invalid base64 ciphertext"),
            Self::MasterPasswordRequired => write!(
                f,
                "entry is encrypted with the master-password scheme; \
                 provide --master-password"
            ),
        }
    }
}

impl std::error::Error for CryptoError {}

// ---------------------------------------------------------------------------
// Nibble cipher (no master password)
// ---------------------------------------------------------------------------

/// MobaXterm's hardcoded 16-char base key.
pub const BASE_KEY: [u8; 16] = *b"0d5e9n1348/U2+67";

const B64_ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn pad_to_20(s: &[u8]) -> Vec<u8> {
    if s.is_empty() {
        return vec![b'0'; 20];
    }
    let mut v = s.to_vec();
    while v.len() < 20 {
        let extra = s.to_vec();
        v.extend_from_slice(&extra);
    }
    v
}

fn upper(v: &[u8]) -> Vec<u8> {
    v.iter().map(|b| b.to_ascii_uppercase()).collect()
}

fn lower(v: &[u8]) -> Vec<u8> {
    v.iter().map(|b| b.to_ascii_lowercase()).collect()
}

/// Craft the 16-byte nibble-cipher key.
///
/// `s1` and `s2` are the seed strings (each repeated onto itself until at
/// least 20 chars long). `key_space = [s1.upper, s2.upper, s1.lower, s2.lower]`;
/// byte `i` of the base key is replaced by `key_space[(i + 1) % 4][i]` when
/// that candidate is in the base64 alphabet and not already present in the key.
///
/// - For `[Passwords]` entries: `s1 = sys_username + sys_hostname`,
///   `s2 = conn_username + conn_hostname`.
/// - For `[Credentials]` entries use [`craft_credential_key`] instead
///   (SessionP alone, per the HyperSine reference implementation).
pub fn craft_key(s1: &str, s2: &str) -> [u8; 16] {
    let s1 = pad_to_20(s1.as_bytes());
    let s2 = pad_to_20(s2.as_bytes());
    let key_space = [upper(&s1), upper(&s2), lower(&s1), lower(&s2)];
    let mut key = BASE_KEY;
    for i in 0..16 {
        let cand = key_space[(i + 1) % 4][i];
        if B64_ALPHABET.contains(&cand) && !key.contains(&cand) {
            key[i] = cand;
        }
    }
    key
}

/// Craft the 16-byte nibble-cipher key for `[Credentials]` entries.
///
/// Per the HyperSine reference implementation, the credential key space is
/// built from `SessionP` alone: `key_space = [s.upper, s.upper, s.lower,
/// s.lower]` — the machine identity is NOT used.
pub fn craft_credential_key(session_p: &str) -> [u8; 16] {
    let s = pad_to_20(session_p.as_bytes());
    let key_space = [upper(&s), upper(&s), lower(&s), lower(&s)];
    let mut key = BASE_KEY;
    for i in 0..16 {
        let cand = key_space[(i + 1) % 4][i];
        if B64_ALPHABET.contains(&cand) && !key.contains(&cand) {
            key[i] = cand;
        }
    }
    key
}

/// Deterministic PRNG (LCG) so the noise insertion is reproducible in tests.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 11
    }
}

/// Encrypt CP1252 plaintext bytes with the nibble cipher.
///
/// Each byte emits the LOW nibble first, then the HIGH nibble (matching the
/// reference implementation). Noise chars (base64 chars not present in the
/// key) are inserted with ~1/3 probability before and after each significant
/// char, mirroring MobaXterm's obfuscation.
pub fn nibble_encrypt(key: &[u8; 16], plaintext: &[u8]) -> String {
    let mut key = *key;
    let mut out = String::new();
    let mut rng = Lcg(0x5eed_5eed);
    for &b in plaintext {
        for nibble in [b & 0x0f, b >> 4] {
            if rng.next().is_multiple_of(3) {
                push_noise(&key, &mut rng, &mut out);
            }
            out.push(key[nibble as usize] as char);
            key.rotate_right(1);
            if rng.next().is_multiple_of(3) {
                push_noise(&key, &mut rng, &mut out);
            }
        }
    }
    out
}

fn push_noise(key: &[u8; 16], rng: &mut Lcg, out: &mut String) {
    let noise: Vec<u8> = B64_ALPHABET
        .iter()
        .copied()
        .filter(|c| !key.contains(c))
        .collect();
    if !noise.is_empty() {
        out.push(noise[rng.next() as usize % noise.len()] as char);
    }
}

/// Decrypt a nibble-cipher ciphertext: keep only chars present in the key
/// (noise is dropped), map each char to its index in the rotating key, and
/// reassemble bytes from nibble pairs (first char = LOW nibble, second =
/// HIGH nibble).
pub fn nibble_decrypt(key: &[u8; 16], ciphertext: &str) -> Result<Vec<u8>, CryptoError> {
    let mut key = *key;
    let mut nibbles = Vec::new();
    for c in ciphertext.bytes() {
        if let Some(pos) = key.iter().position(|&k| k == c) {
            nibbles.push(pos as u8);
            key.rotate_right(1);
        }
    }
    if nibbles.len() % 2 != 0 {
        return Err(CryptoError::OddLength);
    }
    Ok(nibbles
        .chunks(2)
        .map(|pair| (pair[1] << 4) | pair[0])
        .collect())
}

// ---------------------------------------------------------------------------
// AES-256-CFB8 (master password set)
// ---------------------------------------------------------------------------

fn aes256_enc_block(cipher: &Aes256, input: &[u8; 16]) -> [u8; 16] {
    let mut buf = *input;
    cipher.encrypt_block(GenericArray::from_mut_slice(buf.as_mut_slice()));
    buf
}

/// `key = SHA512(master_password)[0..32]`.
pub fn master_key(master_password: &str) -> [u8; 32] {
    let digest = Sha512::digest(master_password.as_bytes());
    let mut key = [0u8; 32];
    key.copy_from_slice(&digest[..32]);
    key
}

/// `IV = AES-256-ECB(key).encrypt(0x00 × 16)` — fixed IV (known weakness,
/// inherited read-only).
pub fn master_iv(key: &[u8; 32]) -> [u8; 16] {
    let cipher = Aes256::new_from_slice(key).expect("32-byte AES-256 key");
    aes256_enc_block(&cipher, &[0u8; 16])
}

fn cfb8(key: &[u8; 32], iv: &[u8; 16], data: &[u8], encrypt: bool) -> Vec<u8> {
    let cipher = Aes256::new_from_slice(key).expect("32-byte AES-256 key");
    let mut reg = *iv;
    let mut out = Vec::with_capacity(data.len());
    for &b in data {
        let keystream = aes256_enc_block(&cipher, &reg);
        let cipher_byte = if encrypt {
            let c = b ^ keystream[0];
            out.push(c);
            c
        } else {
            out.push(b ^ keystream[0]);
            b
        };
        // Shift register: drop first byte, append ciphertext byte.
        reg.copy_within(1.., 0);
        reg[15] = cipher_byte;
    }
    out
}

/// `base64(AES-256-CFB8(key, IV).encrypt(plaintext))`.
pub fn master_encrypt(master_password: &str, plaintext: &[u8]) -> String {
    let key = master_key(master_password);
    let iv = master_iv(&key);
    B64.encode(cfb8(&key, &iv, plaintext, true))
}

/// Decrypt a base64 AES-256-CFB8 ciphertext.
pub fn master_decrypt(master_password: &str, ciphertext_b64: &str) -> Result<Vec<u8>, CryptoError> {
    let data = B64.decode(ciphertext_b64).map_err(|_| CryptoError::InvalidBase64)?;
    let key = master_key(master_password);
    let iv = master_iv(&key);
    Ok(cfb8(&key, &iv, &data, false))
}

// ---------------------------------------------------------------------------
// High-level scheme API
// ---------------------------------------------------------------------------

/// Which MobaXterm crypto scheme to use for decryption.
pub enum Scheme<'a> {
    /// No master password: nibble cipher seeded with the machine identity
    /// (Windows username + computer name of the machine where the file was
    /// written).
    Nibble { sys_user: &'a str, sys_host: &'a str },
    /// Master password set: AES-256-CFB8.
    Master(&'a str),
}

fn decode_cp1252(bytes: &[u8]) -> String {
    let (text, _, _) = WINDOWS_1252.decode(bytes);
    text.into_owned()
}

/// Decrypt one ciphertext with the scheme, honoring the `_@` marker used by
/// newer MobaXterm versions for entries saved with a master password set
/// (the remainder is base64 AES-256-CFB8 ciphertext).
fn decrypt_marked(
    ciphertext: &str,
    nibble_key: &[u8; 16],
    master: Option<&str>,
) -> Result<String, CryptoError> {
    if let Some(rest) = ciphertext.strip_prefix("_@") {
        match master {
            Some(m) => Ok(decode_cp1252(&master_decrypt(m, rest)?)),
            None => Err(CryptoError::MasterPasswordRequired),
        }
    } else {
        match master {
            // Entries without the marker are AES-encrypted too when a master
            // password is set.
            Some(m) => Ok(decode_cp1252(&master_decrypt(m, ciphertext)?)),
            None => Ok(decode_cp1252(&nibble_decrypt(nibble_key, ciphertext)?)),
        }
    }
}

/// Decrypt a `[Passwords]` entry value.
pub fn decrypt_password(
    scheme: &Scheme<'_>,
    conn_user: &str,
    conn_host: &str,
    ciphertext: &str,
) -> Result<String, CryptoError> {
    match scheme {
        Scheme::Nibble { sys_user, sys_host } => {
            let key = craft_key(
                &format!("{sys_user}{sys_host}"),
                &format!("{conn_user}{conn_host}"),
            );
            decrypt_marked(ciphertext, &key, None)
        }
        Scheme::Master(master) => decrypt_marked(ciphertext, &BASE_KEY, Some(master)),
    }
}

/// Decrypt a `[Credentials]` entry value (the part after `username:`).
///
/// In the nibble scheme the key is crafted from the `SessionP` value alone
/// (from `[Misc]` or the registry) — the machine identity is not involved.
pub fn decrypt_credential(
    scheme: &Scheme<'_>,
    session_p: &str,
    ciphertext: &str,
) -> Result<String, CryptoError> {
    match scheme {
        Scheme::Nibble { .. } => {
            let key = craft_credential_key(session_p);
            decrypt_marked(ciphertext, &key, None)
        }
        Scheme::Master(master) => decrypt_marked(ciphertext, &BASE_KEY, Some(master)),
    }
}

/// Split a `[Passwords]` key like `ssh22:user@host`, `rdp:user@host` or plain
/// `user@host` into `(user, host)`.
pub fn split_password_key(key: &str) -> (String, String) {
    let (user_part, host) = match key.split_once('@') {
        Some((u, h)) => (u, h),
        None => (key, ""),
    };
    // Strip a known protocol prefix ("ssh22:", "rdp:", "telnet:", ...).
    let user = match user_part.split_once(':') {
        Some((prefix, u)) if prefix.chars().all(|c| c.is_ascii_alphanumeric()) => u,
        _ => user_part,
    };
    (user.to_string(), host.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_crafting_deterministic_and_modifies_base() {
        let k1 = craft_key("testuserTESTHOST", "aliceexample.com");
        let k2 = craft_key("testuserTESTHOST", "aliceexample.com");
        assert_eq!(k1, k2);
        assert_ne!(k1, BASE_KEY);
        // All key chars are base64-alphabet chars.
        assert!(k1.iter().all(|b| B64_ALPHABET.contains(b)));
        // Key chars stay unique so decryption is unambiguous.
        let mut sorted = k1.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 16);
    }

    #[test]
    fn key_crafting_depends_on_identity() {
        let k1 = craft_key("userAHOSTA", "aliceexample.com");
        let k2 = craft_key("userBHOSTB", "aliceexample.com");
        assert_ne!(k1, k2);
    }

    fn cp1252(s: &str) -> Vec<u8> {
        WINDOWS_1252.encode(s).0.into_owned()
    }

    #[test]
    fn nibble_round_trip() {
        let key = craft_key("sysuserSYSHOST", "connuserconnhost");
        let plaintext = "P@ssw0rd! \u{20AC}\u{00E9}"; // € and é are CP1252 chars
        let ct = nibble_encrypt(&key, &cp1252(plaintext));
        let dec = nibble_decrypt(&key, &ct).unwrap();
        assert_eq!(decode_cp1252(&dec), plaintext);
    }

    #[test]
    fn nibble_round_trip_long() {
        let key = craft_key("devuserDEVBOX_01", "mobausermobaserver");
        let plaintext = "a]very-long_password with (symbols) 0123456789";
        let ct = nibble_encrypt(&key, &cp1252(plaintext));
        let dec = nibble_decrypt(&key, &ct).unwrap();
        assert_eq!(decode_cp1252(&dec), plaintext);
    }

    #[test]
    fn nibble_decrypt_ignores_noise() {
        // Manually build a ciphertext with noise chars interleaved.
        let key = craft_key("sysuserSYSHOST", "connuserconnhost");
        let plaintext = b"ok";
        // Noise-free nibble stream (LOW nibble first, then HIGH):
        let mut k = key;
        let mut clean = String::new();
        for &b in plaintext {
            for nibble in [b & 0x0f, b >> 4] {
                clean.push(k[nibble as usize] as char);
                k.rotate_right(1);
            }
        }
        // Interleave chars that are NOT in the key ("noise") — decryption must
        // drop them.
        let noise: Vec<char> = B64_ALPHABET
            .iter()
            .copied()
            .filter(|c| !key.contains(c))
            .map(|c| c as char)
            .collect();
        assert!(!noise.is_empty());
        let mut noisy = String::new();
        for (i, c) in clean.chars().enumerate() {
            noisy.push(c);
            noisy.push(noise[i % noise.len()]);
        }
        let dec = nibble_decrypt(&key, &noisy).unwrap();
        assert_eq!(dec, plaintext);
    }

    #[test]
    fn nibble_odd_length_rejected() {
        let key = craft_key("sysuserSYSHOST", "connuserconnhost");
        // A single in-key char = one nibble = odd length.
        let one = (key[0] as char).to_string();
        assert!(matches!(nibble_decrypt(&key, &one), Err(CryptoError::OddLength)));
    }

    #[test]
    fn aes256_ecb_fips_vector() {
        // FIPS-197 AES-256 known-answer test: key 603deb...ff4,
        // plaintext 6bc1bee22e409f96e93d7e117393172a -> f3eed1bdb5d2a03c064b5a7e3db181f8.
        let key: [u8; 32] = [
            0x60, 0x3d, 0xeb, 0x10, 0x15, 0xca, 0x71, 0xbe, 0x2b, 0x73, 0xae, 0xf0, 0x85, 0x7d,
            0x77, 0x81, 0x1f, 0x35, 0x2c, 0x07, 0x3b, 0x61, 0x08, 0xd7, 0x2d, 0x98, 0x10, 0xa3,
            0x09, 0x14, 0xdf, 0xf4,
        ];
        let pt: [u8; 16] = [
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93,
            0x17, 0x2a,
        ];
        let cipher = Aes256::new_from_slice(&key).unwrap();
        let ct = aes256_enc_block(&cipher, &pt);
        assert_eq!(
            ct,
            [
                0xf3, 0xee, 0xd1, 0xbd, 0xb5, 0xd2, 0xa0, 0x3c, 0x06, 0x4b, 0x5a, 0x7e, 0x3d,
                0xb1, 0x81, 0xf8
            ]
        );
    }

    #[test]
    fn aes_cfb8_round_trip_with_sha512_test_key() {
        // Self-made vector: key derived from SHA512("test") exactly like the
        // master-password scheme; check decrypt(encrypt(x)) == x.
        let key = master_key("test");
        let iv = master_iv(&key);
        let plaintext = b"hello pxterm world";
        let ct = cfb8(&key, &iv, plaintext, true);
        assert_ne!(ct, plaintext);
        let dt = cfb8(&key, &iv, &ct, false);
        assert_eq!(dt, plaintext);
        // Empty input stays empty.
        assert_eq!(cfb8(&key, &iv, b"", true), Vec::<u8>::new());
    }

    #[test]
    fn master_scheme_round_trip_base64() {
        let plaintext = "s3cret!\u{20AC}";
        let ct = master_encrypt("hunter2", &cp1252(plaintext));
        let dec = master_decrypt("hunter2", &ct).unwrap();
        assert_eq!(decode_cp1252(&dec), plaintext);
        // Fixed IV makes encryption deterministic (MobaXterm's known weakness,
        // reproduced read-only).
        assert_eq!(master_encrypt("hunter2", &cp1252(plaintext)), ct);
    }

    #[test]
    fn master_scheme_wrong_password_differs() {
        let ct = master_encrypt("hunter2", b"secret");
        let dec = master_decrypt("hunter3", &ct).unwrap();
        assert_ne!(dec, b"secret");
    }

    #[test]
    fn split_password_key_variants() {
        assert_eq!(
            split_password_key("ssh22:alice@192.0.2.1"),
            ("alice".to_string(), "192.0.2.1".to_string())
        );
        assert_eq!(
            split_password_key("rdp:bob@host"),
            ("bob".to_string(), "host".to_string())
        );
        assert_eq!(
            split_password_key("carol@host"),
            ("carol".to_string(), "host".to_string())
        );
    }

    #[test]
    fn high_level_nibble_scheme_round_trip() {
        let scheme = Scheme::Nibble {
            sys_user: "sysuser",
            sys_host: "SYSHOST",
        };
        let key = craft_key("sysuserSYSHOST", "alice192.0.2.1");
        let ct = nibble_encrypt(&key, b"pw");
        let dec = decrypt_password(&scheme, "alice", "192.0.2.1", &ct).unwrap();
        assert_eq!(dec, "pw");
    }

    #[test]
    fn high_level_credential_uses_session_p() {
        let scheme = Scheme::Nibble {
            sys_user: "sysuser",
            sys_host: "SYSHOST",
        };
        let key = craft_credential_key("1234567890");
        let ct = nibble_encrypt(&key, b"cpw");
        let dec = decrypt_credential(&scheme, "1234567890", &ct).unwrap();
        assert_eq!(dec, "cpw");
    }

    #[test]
    fn at_marker_requires_master_password() {
        let scheme_nibble = Scheme::Nibble {
            sys_user: "sysuser",
            sys_host: "SYSHOST",
        };
        // `_@` + base64(AES-CFB8): newer MobaXterm marker for master-password
        // entries; without a master password we must report it, not garble it.
        let ct = format!("_@{}", master_encrypt("hunter2", b"pw"));
        assert!(matches!(
            decrypt_password(&scheme_nibble, "alice", "192.0.2.1", &ct),
            Err(CryptoError::MasterPasswordRequired)
        ));
        let scheme_master = Scheme::Master("hunter2");
        let dec = decrypt_password(&scheme_master, "alice", "192.0.2.1", &ct).unwrap();
        assert_eq!(dec, "pw");
    }
}
