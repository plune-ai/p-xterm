//! Session secrets (passwords, key passphrases) in the operating system's
//! credential store, never on disk in PXterm's own files.

pub use keyring::Error;

const SERVICE: &str = "PXterm";

/// The account a secret is filed under: `user@host:port`, plus a `#kind`
/// suffix so a password and a key passphrase of one session do not collide.
pub fn account(user: &str, host: &str, port: u16, kind: &str) -> String {
    format!("{user}@{host}:{port}#{kind}")
}

pub fn get(account: &str) -> Result<Option<String>, Error> {
    match keyring::Entry::new(SERVICE, account)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn set(account: &str, secret: &str) -> Result<(), Error> {
    keyring::Entry::new(SERVICE, account)?.set_password(secret)
}

/// Removing a secret that is not there is not an error.
pub fn delete(account: &str) -> Result<(), Error> {
    match keyring::Entry::new(SERVICE, account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(e),
    }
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
        assert_eq!(get(&acc).unwrap(), None);
        set(&acc, "s3cr3t").unwrap();
        assert_eq!(get(&acc).unwrap().as_deref(), Some("s3cr3t"));
        set(&acc, "changed").unwrap();
        assert_eq!(get(&acc).unwrap().as_deref(), Some("changed"));
        delete(&acc).unwrap();
        delete(&acc).unwrap();
        assert_eq!(get(&acc).unwrap(), None);
    }
}
