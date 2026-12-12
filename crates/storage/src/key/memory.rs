//! An in-memory key provider for tests and CI.

use std::sync::Mutex;

use super::{DatabaseKey, KeyProvider};
use crate::error::{StorageError, StorageResult};

/// Keeps the database key in memory only. For tests and CI; never used by
/// the app itself, because the key would be lost when the app closes.
///
/// It can also pretend the key store is unavailable, to test that the
/// database is left untouched in that case.
#[derive(Debug, Default)]
pub struct MemoryKeyProvider {
    key: Mutex<Option<DatabaseKey>>,
    unavailable: Mutex<bool>,
}

impl MemoryKeyProvider {
    /// An empty provider: no key saved yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A provider that already holds `key`.
    pub fn with_key(key: DatabaseKey) -> Self {
        Self {
            key: Mutex::new(Some(key)),
            unavailable: Mutex::new(false),
        }
    }

    /// Makes every later call fail as if the key store could not be reached
    /// (`true`), or work again (`false`).
    pub fn set_unavailable(&self, unavailable: bool) {
        if let Ok(mut flag) = self.unavailable.lock() {
            *flag = unavailable;
        }
    }

    /// The key currently held, if any.
    pub fn current_key(&self) -> Option<DatabaseKey> {
        self.key.lock().ok().and_then(|key| key.clone())
    }

    fn check_available(&self) -> StorageResult<()> {
        match self.unavailable.lock() {
            Ok(flag) if !*flag => Ok(()),
            _ => Err(StorageError::KeyStoreUnavailable),
        }
    }
}

impl KeyProvider for MemoryKeyProvider {
    fn load_key(&self) -> StorageResult<Option<DatabaseKey>> {
        self.check_available()?;
        let key = self
            .key
            .lock()
            .map_err(|_| StorageError::KeyStoreUnavailable)?;
        Ok(key.clone())
    }

    fn save_new_key(&self, new_key: &DatabaseKey) -> StorageResult<()> {
        self.check_available()?;
        let mut key = self
            .key
            .lock()
            .map_err(|_| StorageError::KeyStoreUnavailable)?;
        if key.is_some() {
            return Err(StorageError::KeyAlreadyExists);
        }
        *key = Some(new_key.clone());
        Ok(())
    }
}
