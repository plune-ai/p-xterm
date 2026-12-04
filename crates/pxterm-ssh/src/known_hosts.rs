//! Host-key trust on top of russh's OpenSSH-format known_hosts helpers.
//!
//! PXterm keeps its own file (the app passes the path), in OpenSSH format, so
//! entries can be copied to and from `~/.ssh/known_hosts`.

use std::path::Path;

use std::io::Write;

use russh::keys::known_hosts::{check_known_hosts_path, known_host_keys_path};
use russh::keys::{HashAlg, PublicKey};

/// What the known_hosts file says about a server key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKeyStatus {
    /// The exact key is recorded for this host.
    Trusted,
    /// No key of this algorithm is recorded for this host.
    Unknown,
    /// A different key of the same algorithm is recorded: possible MITM.
    Changed,
}

/// `SHA256:…` fingerprint, as OpenSSH prints it.
pub fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

pub fn check(path: &Path, host: &str, port: u16, key: &PublicKey) -> std::io::Result<HostKeyStatus> {
    match check_known_hosts_path(host, port, key, path) {
        Ok(true) => Ok(HostKeyStatus::Trusted),
        Ok(false) => Ok(HostKeyStatus::Unknown),
        Err(russh::keys::Error::KeyChanged { .. }) => Ok(HostKeyStatus::Changed),
        Err(e) => Err(std::io::Error::other(e.to_string())),
    }
}

/// Record `key` for `host:port`, dropping any other key of the same algorithm
/// recorded for it first (the «replace» answer to a changed-key warning).
pub fn trust(path: &Path, host: &str, port: u16, key: &PublicKey) -> std::io::Result<()> {
    forget_algorithm(path, host, port, key)?;
    // Written here, not with russh's learn_known_hosts_path: that one starts a new file with a blank line.
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let sep = if existing.is_empty() || existing.ends_with('\n') { "" } else { "\n" };
    let host_field = if port == 22 { host.to_string() } else { format!("[{host}]:{port}") };
    let key = key.to_openssh().map_err(|e| std::io::Error::other(e.to_string()))?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "{sep}{host_field} {key}")
}

fn forget_algorithm(path: &Path, host: &str, port: u16, key: &PublicKey) -> std::io::Result<()> {
    let stale: Vec<usize> = known_host_keys_path(host, port, path)
        .map_err(|e| std::io::Error::other(e.to_string()))?
        .into_iter()
        .filter(|(_, k)| k.algorithm() == key.algorithm() && k != key)
        .map(|(line, _)| line)
        .collect();
    if stale.is_empty() {
        return Ok(());
    }
    // ponytail: russh numbers lines from 1 and skips `#` comment lines; mirror that exactly.
    let text = std::fs::read_to_string(path)?;
    let mut counter = 0;
    let kept: String = text
        .split_inclusive('\n')
        .filter(|l| {
            if l.starts_with('#') {
                return true;
            }
            counter += 1;
            !stale.contains(&counter)
        })
        .collect();
    std::fs::write(path, kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    const KEYS: [&str; 3] = [
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJwjI/URRiMST9J23qYgQQwdQPmHPeeikqH+YggJMFvN",
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKJb/OEJR9BOh/ken+a4lyrihdpZvlll/2Xj6XusDepi",
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIBx/7rRd/xBM1TtVsC500CiQnNWFMsC5ahy+0aVYcRTX",
    ];

    fn keys() -> (PublicKey, PublicKey, PublicKey) {
        let k = |i: usize| PublicKey::from_openssh(KEYS[i]).unwrap();
        (k(0), k(1), k(2))
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("pxterm-kh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn unknown_then_trusted_then_changed_then_replaced() {
        let path = tmp("cycle");
        let (a, b, _) = keys();
        assert_eq!(check(&path, "h", 2222, &a).unwrap(), HostKeyStatus::Unknown);
        trust(&path, "h", 2222, &a).unwrap();
        assert_eq!(check(&path, "h", 2222, &a).unwrap(), HostKeyStatus::Trusted);
        assert_eq!(check(&path, "h", 2222, &b).unwrap(), HostKeyStatus::Changed);
        // other ports and hosts are separate entries
        assert_eq!(check(&path, "h", 22, &b).unwrap(), HostKeyStatus::Unknown);
        assert_eq!(check(&path, "other", 2222, &b).unwrap(), HostKeyStatus::Unknown);
        trust(&path, "h", 2222, &b).unwrap();
        assert_eq!(check(&path, "h", 2222, &b).unwrap(), HostKeyStatus::Trusted);
        assert_eq!(check(&path, "h", 2222, &a).unwrap(), HostKeyStatus::Changed);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn replace_keeps_comments_and_other_hosts() {
        let path = tmp("keep");
        let (a, b, c) = keys();
        trust(&path, "keep", 22, &c).unwrap();
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.insert_str(0, "# a comment\n");
        std::fs::write(&path, text).unwrap();
        trust(&path, "h", 22, &a).unwrap();
        trust(&path, "h", 22, &b).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# a comment\n"));
        assert_eq!(text.lines().filter(|l| l.starts_with("h ")).count(), 1);
        assert!(!text.contains("\n\n"), "no blank lines: {text:?}");
        assert_eq!(check(&path, "keep", 22, &c).unwrap(), HostKeyStatus::Trusted);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fingerprint_is_openssh_style() {
        assert!(fingerprint(&keys().0).starts_with("SHA256:"));
    }
}
