//! Database encryption keys and where they are kept.
//!
//! A database key is 32 random bytes (256 bits). It is generated once, when a
//! genuinely new database is created, and saved by a [`KeyProvider`]. On
//! Windows the provider is Windows Credential Manager (see
//! [`CredentialStoreKeyProvider`] and decision 0002). Tests and CI use
//! [`MemoryKeyProvider`].
//!
//! Key bytes are wiped from memory when they are dropped, and `Debug` output
//! never shows them.

mod credential_store;
mod memory;

pub use credential_store::{
    CredentialStoreKeyProvider, KEY_ACCOUNT, KEY_SERVICE, WINDOWS_CREDENTIAL_TARGET,
};
pub use memory::MemoryKeyProvider;

use zeroize::Zeroizing;

use crate::error::{StorageError, StorageResult};

/// Length of a database key in bytes (256 bits).
pub const KEY_LEN: usize = 32;

/// A 256-bit database encryption key. Wiped from memory when dropped.
#[derive(Clone)]
pub struct DatabaseKey(Zeroizing<[u8; KEY_LEN]>);

impl DatabaseKey {
    /// Generates a new random key from the operating system's secure random
    /// number generator.
    pub fn generate() -> StorageResult<Self> {
        let mut bytes = Zeroizing::new([0u8; KEY_LEN]);
        getrandom::fill(bytes.as_mut_slice()).map_err(|_| StorageError::RandomUnavailable)?;
        Ok(Self(bytes))
    }

    /// Builds a key from saved bytes. Refuses anything that is not exactly
    /// 32 bytes.
    pub fn from_bytes(bytes: &[u8]) -> StorageResult<Self> {
        let array: [u8; KEY_LEN] = bytes.try_into().map_err(|_| StorageError::KeyInvalid)?;
        Ok(Self(Zeroizing::new(array)))
    }

    /// The raw key bytes, for saving in a key store.
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    /// The key as a SQLCipher raw-key literal: `x'<64 hex digits>'`.
    ///
    /// Passing a raw key tells SQLCipher to use these bytes directly instead
    /// of stretching a password. Stretching adds nothing for a random 256-bit
    /// key and would cost hundreds of milliseconds on every start.
    pub(crate) fn sqlcipher_literal(&self) -> Zeroizing<String> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut literal = Zeroizing::new(String::with_capacity(KEY_LEN * 2 + 3));
        literal.push_str("x'");
        for byte in self.0.iter() {
            literal.push(char::from(HEX[usize::from(byte >> 4)]));
            literal.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        literal.push('\'');
        literal
    }
}

impl std::fmt::Debug for DatabaseKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DatabaseKey(<redacted>)")
    }
}

impl PartialEq for DatabaseKey {
    fn eq(&self, other: &Self) -> bool {
        // Constant-time comparison is not needed: keys are only compared in
        // tests and in the read-back check after saving.
        self.0.as_slice() == other.0.as_slice()
    }
}

impl Eq for DatabaseKey {}

/// Somewhere the database key is kept between runs of the app.
pub trait KeyProvider {
    /// Loads the saved key. Returns `Ok(None)` when no key has ever been
    /// saved, and an error when the store cannot be read or the saved value
    /// is not a valid key.
    fn load_key(&self) -> StorageResult<Option<DatabaseKey>>;

    /// Saves a newly generated key. Must refuse with
    /// [`StorageError::KeyAlreadyExists`] if a key is already saved: an
    /// existing key is never replaced, because that would lock the existing
    /// database forever.
    fn save_new_key(&self, key: &DatabaseKey) -> StorageResult<()>;
}

#[cfg(test)]
mod tests {
    use super::{DatabaseKey, KEY_LEN};
    use crate::error::StorageError;

    #[test]
    fn generated_keys_are_random_and_full_length() {
        let a = DatabaseKey::generate().unwrap();
        let b = DatabaseKey::generate().unwrap();
        assert_eq!(a.as_bytes().len(), KEY_LEN);
        assert_ne!(a, b);
    }

    #[test]
    fn from_bytes_refuses_wrong_length() {
        assert!(matches!(
            DatabaseKey::from_bytes(&[1, 2, 3]),
            Err(StorageError::KeyInvalid)
        ));
        assert!(DatabaseKey::from_bytes(&[7; KEY_LEN]).is_ok());
    }

    #[test]
    fn sqlcipher_literal_is_hex() {
        let key = DatabaseKey::from_bytes(&[0xab; KEY_LEN]).unwrap();
        let literal = key.sqlcipher_literal();
        assert_eq!(literal.len(), 67);
        assert!(literal.starts_with("x'abab"));
        assert!(literal.ends_with("ab'"));
    }

    #[test]
    fn debug_never_shows_the_key() {
        let key = DatabaseKey::from_bytes(&[0xab; KEY_LEN]).unwrap();
        assert_eq!(format!("{key:?}"), "DatabaseKey(<redacted>)");
    }
}
