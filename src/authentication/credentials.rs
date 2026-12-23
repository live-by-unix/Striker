use crate::utils::{Result, StrikerError};
use keyring::Entry;

const SERVICE: &str = "dev.striker.email";

fn entry(account_id: &str, kind: &str) -> Result<Entry> {
    Entry::new(SERVICE, &format!("{}:{}", account_id, kind))
        .map_err(|e| StrikerError::Keyring(e.to_string()))
}

/// Store a secret in the OS credential store (Keychain / Credential Manager / Secret Service).
pub fn set_secret(account_id: &str, kind: &str, secret: &str) -> Result<()> {
    entry(account_id, kind)?
        .set_password(secret)
        .map_err(|e| StrikerError::Keyring(e.to_string()))
}

pub fn get_secret(account_id: &str, kind: &str) -> Result<Option<String>> {
    match entry(account_id, kind)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(StrikerError::Keyring(e.to_string())),
    }
}

pub fn delete_secret(account_id: &str, kind: &str) -> Result<()> {
    match entry(account_id, kind)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(StrikerError::Keyring(e.to_string())),
    }
}

pub const KIND_PASSWORD: &str = "password";
pub const KIND_OAUTH_REFRESH: &str = "oauth_refresh";
pub const KIND_OAUTH_ACCESS: &str = "oauth_access";
