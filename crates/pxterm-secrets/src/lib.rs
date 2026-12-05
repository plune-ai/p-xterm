//! Session secrets (passwords, key passphrases) in the operating system's
//! credential store, never on disk in PXterm's own files.

pub mod master;

pub use keyring::Error;
pub use master::MasterKey;

/// `PXTERM_KEYCHAIN_SERVICE` overrides it, so tests never touch the user's own secrets.
fn service() -> String {
    std::env::var("PXTERM_KEYCHAIN_SERVICE").unwrap_or_else(|_| "PXterm".into())
}
/// Holds the list of accounts PXterm has written (names only, no secrets),
/// so turning the master password on or off can re-seal every one of them.
const INDEX: &str = "pxterm#index";

#[derive(Debug)]
pub enum SecretError {
    Store(Error),
    /// Sealed with the master password, and PXterm is locked (or it was sealed with another one).
    Locked,
}

impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(e) => write!(f, "{e}"),
            Self::Locked => f.write_str("PXterm is locked: enter the master password to use saved passwords"),
        }
    }
}

impl From<Error> for SecretError {
    fn from(e: Error) -> Self {
        Self::Store(e)
    }
}

/// The account a secret is filed under: `user@host:port`, plus a `#kind`
/// suffix so a password and a key passphrase of one session do not collide.
pub fn account(user: &str, host: &str, port: u16, kind: &str) -> String {
    format!("{user}@{host}:{port}#{kind}")
}

fn raw_get(account: &str) -> Result<Option<String>, Error> {
    match keyring::Entry::new(&service(), account)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(e),
    }
}

/// A sealed secret needs `key`; a plain one (saved before the master password) is returned as is.
pub fn get(account: &str, key: Option<&MasterKey>) -> Result<Option<String>, SecretError> {
    match raw_get(account)? {
        Some(v) if master::is_sealed(&v) => key.and_then(|k| master::open(k, &v)).map(Some).ok_or(SecretError::Locked),
        other => Ok(other),
    }
}

/// Seals with `key` when the master password is on.
pub fn set(account: &str, secret: &str, key: Option<&MasterKey>) -> Result<(), Error> {
    let value = match key {
        Some(k) => master::seal(k, secret),
        None => secret.to_string(),
    };
    keyring::Entry::new(&service(), account)?.set_password(&value)?;
    let mut index = accounts()?;
    if !index.iter().any(|a| a == account) {
        index.push(account.to_string());
        keyring::Entry::new(&service(), INDEX)?.set_password(&index.join("\n"))?;
    }
    Ok(())
}

/// Removing a secret that is not there is not an error.
pub fn delete(account: &str) -> Result<(), Error> {
    match keyring::Entry::new(&service(), account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => {}
        Err(e) => return Err(e),
    }
    let index = accounts()?;
    if index.iter().any(|a| a == account) {
        let rest: Vec<_> = index.into_iter().filter(|a| a != account).collect();
        keyring::Entry::new(&service(), INDEX)?.set_password(&rest.join("\n"))?;
    }
    Ok(())
}

/// Every account PXterm has written a secret for.
pub fn accounts() -> Result<Vec<String>, Error> {
    Ok(raw_get(INDEX)?.map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default())
}

/// Re-store each existing secret of `accounts`: opened with `from`, sealed with `to`
/// (`None` = plain). Turning the master password on is `(None, Some)`, off is `(Some, None)`.
/// Returns how many were re-stored; stops at the first one it cannot open.
pub fn reseal(accounts: &[String], from: Option<&MasterKey>, to: Option<&MasterKey>) -> Result<usize, SecretError> {
    let mut n = 0;
    for acc in accounts {
        if let Some(secret) = get(acc, from)? {
            set(acc, &secret, to)?;
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_separates_kinds() {
        assert_eq!(account("u", "h", 22, "password"), "u@h:22#password");
        assert_ne!(account("u", "h", 22, "password"), account("u", "h", 22, "passphrase"));
    }

    /// Writes to the real OS store; runs only with `PXTERM_TEST_KEYCHAIN=1`
    /// (CI: Windows, whose Credential Manager needs no unlock prompt).
    #[test]
    fn round_trip_in_the_os_store() {
        if std::env::var("PXTERM_TEST_KEYCHAIN").as_deref() != Ok("1") {
            return;
        }
        let acc = account("pxterm-test", "example.invalid", 22, &format!("t{}", std::process::id()));
        delete(&acc).unwrap();
        assert!(get(&acc, None).unwrap().is_none());
        set(&acc, "s3cr3t", None).unwrap();
        assert_eq!(get(&acc, None).unwrap().as_deref(), Some("s3cr3t"));
        assert!(accounts().unwrap().contains(&acc));

        // Master password on: sealed in the store, locked without the key.
        let (_, key) = master::MasterFile::create("Test-Master-1").unwrap();
        assert_eq!(reseal(std::slice::from_ref(&acc), None, Some(&key)).unwrap(), 1);
        assert!(matches!(get(&acc, None), Err(SecretError::Locked)));
        assert!(master::is_sealed(&raw_get(&acc).unwrap().unwrap()));
        assert_eq!(get(&acc, Some(&key)).unwrap().as_deref(), Some("s3cr3t"));
        // And off again: plain.
        reseal(std::slice::from_ref(&acc), Some(&key), None).unwrap();
        assert_eq!(raw_get(&acc).unwrap().as_deref(), Some("s3cr3t"));

        delete(&acc).unwrap();
        delete(&acc).unwrap();
        assert!(get(&acc, None).unwrap().is_none());
        assert!(!accounts().unwrap().contains(&acc));
    }
}
