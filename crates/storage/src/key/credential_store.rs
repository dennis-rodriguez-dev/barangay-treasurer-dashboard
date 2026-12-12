//! Keeps the database key in an operating system credential store through
//! `keyring-core`. On Windows this is Windows Credential Manager.

use std::collections::HashMap;
use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error as KeyringError};

use super::{DatabaseKey, KeyProvider};
use crate::error::{StorageError, StorageResult};

/// Service name for the key: the app's permanent identifier.
pub const KEY_SERVICE: &str = "ph.dennisrodriguez.barangaytreasurer";

/// Account name for the key within the service.
pub const KEY_ACCOUNT: &str = "database-key";

/// Name shown in Windows Credential Manager (Control Panel > Credential
/// Manager > Windows Credentials).
pub const WINDOWS_CREDENTIAL_TARGET: &str = "ph.dennisrodriguez.barangaytreasurer/database-key";

/// Saves the database key in a `keyring-core` credential store.
///
/// Use [`CredentialStoreKeyProvider::windows`] in the app. Tests use
/// [`CredentialStoreKeyProvider::new`] with `keyring_core::mock::Store`.
pub struct CredentialStoreKeyProvider {
    store: Arc<CredentialStore>,
    modifiers: Vec<(&'static str, String)>,
}

impl std::fmt::Debug for CredentialStoreKeyProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialStoreKeyProvider")
            .field("modifiers", &self.modifiers)
            .finish_non_exhaustive()
    }
}

impl CredentialStoreKeyProvider {
    /// Uses `store` with no store-specific options.
    pub fn new(store: Arc<CredentialStore>) -> Self {
        Self {
            store,
            modifiers: Vec::new(),
        }
    }

    /// Windows Credential Manager, with the key saved as a generic credential
    /// that stays on this computer (`Local` persistence, so it never roams to
    /// other computers through a domain profile).
    #[cfg(windows)]
    pub fn windows() -> StorageResult<Self> {
        Self::windows_with_target(WINDOWS_CREDENTIAL_TARGET)
    }

    /// Windows Credential Manager with a different credential name. Used by
    /// the Windows tests to work with a disposable test credential instead of
    /// the app's real key, and by a disposable development profile in debug
    /// builds ([`crate::dev_profile`]). Installed (release) builds always use
    /// [`CredentialStoreKeyProvider::windows`].
    #[cfg(windows)]
    pub fn windows_with_target(target: &str) -> StorageResult<Self> {
        let store: Arc<CredentialStore> = windows_native_keyring_store::Store::new()
            .map_err(|_| StorageError::KeyStoreUnavailable)?;
        Ok(Self {
            store,
            modifiers: vec![
                ("target", target.to_owned()),
                ("persistence", String::from("Local")),
            ],
        })
    }

    /// No supported credential store on this platform.
    #[cfg(not(windows))]
    pub fn windows() -> StorageResult<Self> {
        Err(StorageError::UnsupportedPlatform)
    }

    /// No supported credential store on this platform.
    #[cfg(not(windows))]
    pub fn windows_with_target(_target: &str) -> StorageResult<Self> {
        Err(StorageError::UnsupportedPlatform)
    }

    fn entry(&self) -> StorageResult<Entry> {
        let modifiers: HashMap<&str, &str> = self
            .modifiers
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        Entry::new_in_store_with_modifiers(&self.store, KEY_SERVICE, KEY_ACCOUNT, &modifiers)
            .map_err(map_keyring_error)
    }
}

impl KeyProvider for CredentialStoreKeyProvider {
    fn load_key(&self) -> StorageResult<Option<DatabaseKey>> {
        match self.entry()?.get_secret() {
            Ok(secret) => {
                let secret = zeroize::Zeroizing::new(secret);
                DatabaseKey::from_bytes(&secret).map(Some)
            }
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn save_new_key(&self, key: &DatabaseKey) -> StorageResult<()> {
        // Never replace an existing key: that would make the existing
        // database impossible to open.
        if self.load_key()?.is_some() {
            return Err(StorageError::KeyAlreadyExists);
        }
        self.entry()?
            .set_secret(key.as_bytes())
            .map_err(map_keyring_error)?;
        // Read it back so a store that silently failed is caught before any
        // data is written with this key.
        match self.load_key()? {
            Some(saved) if saved == *key => Ok(()),
            _ => Err(StorageError::KeyStoreUnavailable),
        }
    }
}

fn map_keyring_error(error: KeyringError) -> StorageError {
    match error {
        KeyringError::NoEntry => StorageError::KeyMissing,
        KeyringError::BadEncoding(_) | KeyringError::BadDataFormat(_, _) => {
            StorageError::KeyInvalid
        }
        _ => StorageError::KeyStoreUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use keyring_core::{CredentialStore, Error as KeyringError, mock};

    use super::CredentialStoreKeyProvider;
    use crate::error::StorageError;
    use crate::key::{DatabaseKey, KeyProvider};

    fn provider() -> CredentialStoreKeyProvider {
        let store: Arc<CredentialStore> = mock::Store::new().unwrap();
        CredentialStoreKeyProvider::new(store)
    }

    #[test]
    fn no_key_until_one_is_saved() {
        let provider = provider();
        assert!(provider.load_key().unwrap().is_none());
        let key = DatabaseKey::generate().unwrap();
        provider.save_new_key(&key).unwrap();
        assert_eq!(provider.load_key().unwrap(), Some(key));
    }

    #[test]
    fn an_existing_key_is_never_replaced() {
        let provider = provider();
        let first = DatabaseKey::generate().unwrap();
        provider.save_new_key(&first).unwrap();
        let second = DatabaseKey::generate().unwrap();
        assert!(matches!(
            provider.save_new_key(&second),
            Err(StorageError::KeyAlreadyExists)
        ));
        assert_eq!(provider.load_key().unwrap(), Some(first));
    }

    #[test]
    fn a_damaged_key_is_reported() {
        let provider = provider();
        provider.entry().unwrap().set_secret(b"short").unwrap();
        assert!(matches!(provider.load_key(), Err(StorageError::KeyInvalid)));
    }

    #[test]
    fn store_failures_are_reported_as_unavailable() {
        let provider = provider();
        let entry = provider.entry().unwrap();
        let cred: &mock::Cred = entry.as_any().downcast_ref().unwrap();
        cred.set_error(KeyringError::PlatformFailure("locked".into()));
        assert!(matches!(
            provider.load_key(),
            Err(StorageError::KeyStoreUnavailable)
        ));
    }

    #[cfg(not(windows))]
    #[test]
    fn windows_store_is_unsupported_elsewhere() {
        assert!(matches!(
            CredentialStoreKeyProvider::windows(),
            Err(StorageError::UnsupportedPlatform)
        ));
    }
}
