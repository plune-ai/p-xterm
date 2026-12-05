//! Optional master password (WBS 4.2.2.2): one more layer over the OS store.
//!
//! Off: secrets sit in the OS store as they are. On: each one is stored as
//! `pxmp1:` + base64(nonce ‖ AES-256-GCM ciphertext), the key derived from the
//! master password with Argon2id. The password itself is never stored:
//! `master.json` keeps the salt, the Argon2 cost and a sealed check value
//! that tells a right password from a wrong one.

use std::io;
use std::path::Path;

use aes_gcm::aead::{Aead, Nonce};
use aes_gcm::{Aes256Gcm, Key, KeyInit};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const PREFIX: &str = "pxmp1:";
const CHECK: &str = "pxterm-master-check";
pub const MIN_LEN: usize = 8;

/// At least 8 characters from 3 of 4 classes: lower case, upper case, digits, other.
// ponytail: no upper length cap (MobaXterm's 12) — a cap only weakens the password.
pub fn check_policy(password: &str) -> Result<(), String> {
    let classes = [
        password.chars().any(char::is_lowercase),
        password.chars().any(char::is_uppercase),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_alphanumeric()),
    ];
    if password.chars().count() < MIN_LEN || classes.iter().filter(|c| **c).count() < 3 {
        return Err(format!(
            "the master password needs at least {MIN_LEN} characters and 3 of: lower case, upper case, digits, symbols"
        ));
    }
    Ok(())
}

/// The derived key, wiped from memory when dropped.
#[derive(Clone)]
pub struct MasterKey(Zeroizing<[u8; 32]>);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasterFile {
    pub version: u32,
    /// Base64, 16 bytes.
    pub salt: String,
    /// Argon2id cost: memory in KiB, passes, lanes.
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    /// `CHECK`, sealed with the key.
    pub check: String,
}

impl MasterFile {
    /// New master password: checks the policy, picks a fresh salt.
    pub fn create(password: &str) -> io::Result<(Self, MasterKey)> {
        check_policy(password).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|e| io::Error::other(e.to_string()))?;
        // OWASP's Argon2id baseline is 19 MiB, 2 passes; this spends more on purpose.
        let (m_cost, t_cost, p_cost) = (64 * 1024, 3, 1);
        let key = derive(password, &salt, m_cost, t_cost, p_cost)?;
        let file = Self { version: 1, salt: B64.encode(salt), m_cost, t_cost, p_cost, check: seal(&key, CHECK) };
        Ok((file, key))
    }

    /// `None` for a wrong password.
    pub fn unlock(&self, password: &str) -> io::Result<Option<MasterKey>> {
        let salt = B64.decode(&self.salt).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let key = derive(password, &salt, self.m_cost, self.t_cost, self.p_cost)?;
        Ok((open(&key, &self.check).as_deref() == Some(CHECK)).then_some(key))
    }

    pub fn load(path: &Path) -> io::Result<Option<Self>> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| {
                io::Error::new(io::ErrorKind::InvalidData, format!("{} is damaged: {e}", path.display()))
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Atomic: a temporary file next to it, then renamed over.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).map_err(io::Error::other)?)?;
        std::fs::rename(tmp, path)
    }
}

fn derive(password: &str, salt: &[u8], m: u32, t: u32, p: u32) -> io::Result<MasterKey> {
    let params = Params::new(m, t, p, Some(32)).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, out.as_mut())
        .map_err(|e| io::Error::other(e.to_string()))?;
    Ok(MasterKey(out))
}

pub fn is_sealed(stored: &str) -> bool {
    stored.starts_with(PREFIX)
}

pub fn seal(key: &MasterKey, secret: &str) -> String {
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).expect("the OS random source failed");
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(*key.0));
    let ct = cipher
        .encrypt(&Nonce::<Aes256Gcm>::from(nonce), secret.as_bytes())
        .expect("AES-GCM encrypts any short secret");
    let mut blob = nonce.to_vec();
    blob.extend(ct);
    format!("{PREFIX}{}", B64.encode(blob))
}

/// `None` if it was sealed with another key or is damaged.
pub fn open(key: &MasterKey, sealed: &str) -> Option<String> {
    let blob = B64.decode(sealed.strip_prefix(PREFIX)?).ok()?;
    if blob.len() < 12 {
        return None;
    }
    let (nonce, ct) = blob.split_at(12);
    let nonce: [u8; 12] = nonce.try_into().ok()?;
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(*key.0));
    let plain = cipher.decrypt(&Nonce::<Aes256Gcm>::from(nonce), ct).ok()?;
    String::from_utf8(plain).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_needs_length_and_three_classes() {
        assert!(check_policy("Short1!").is_err());
        assert!(check_policy("alllowercase1").is_err());
        assert!(check_policy("lower-and-1").is_ok());
        assert!(check_policy("Upper1lower").is_ok());
        assert!(check_policy("Пароль-123").is_ok());
    }

    #[test]
    fn right_password_unlocks_and_opens_wrong_one_does_not() {
        let (file, key) = MasterFile::create("Correct-Horse-9").unwrap();
        let sealed = seal(&key, "ssh-secret");
        assert!(is_sealed(&sealed) && !sealed.contains("ssh-secret"));
        assert_ne!(sealed, seal(&key, "ssh-secret"), "a fresh nonce each time");

        let again = file.unlock("Correct-Horse-9").unwrap().expect("right password");
        assert_eq!(open(&again, &sealed).as_deref(), Some("ssh-secret"));
        assert!(file.unlock("Correct-Horse-8").unwrap().is_none());

        let (_, other) = MasterFile::create("Other-Pass-77").unwrap();
        assert_eq!(open(&other, &sealed), None);
        assert_eq!(open(&key, "pxmp1:AAAA"), None);
        assert_eq!(open(&key, "plain"), None);
    }

    #[test]
    fn file_round_trips_without_the_password() {
        let dir = std::env::temp_dir().join(format!("pxterm-master-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("master.json");
        assert!(MasterFile::load(&path).unwrap().is_none());
        let (file, _) = MasterFile::create("Saved-Pass-42").unwrap();
        file.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("Saved-Pass-42"), "{text}");
        let loaded = MasterFile::load(&path).unwrap().unwrap();
        assert!(loaded.unlock("Saved-Pass-42").unwrap().is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
