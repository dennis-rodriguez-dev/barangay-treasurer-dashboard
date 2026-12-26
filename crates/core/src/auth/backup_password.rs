//! The backup password and the key made from it (M4-01, decision 0019).
//!
//! A backup file is encrypted with a key derived from a password typed for
//! that backup, so it opens on any computer and never depends on Windows
//! Credential Manager. Someone who steals a backup file can guess at its
//! password for as long as they like, with no lockout, so the password must
//! be longer than a login password and the derivation costs more.

use zeroize::Zeroizing;

use super::password::{HashCost, MAX_PASSWORD_CHARS, argon2};
use crate::error::{CoreError, CoreResult};

/// Fewest characters in a backup password.
pub const MIN_BACKUP_PASSWORD_CHARS: usize = 12;

/// Bytes of random salt in a backup file's header.
pub const BACKUP_SALT_BYTES: usize = 16;

/// Bytes in a backup key.
pub const BACKUP_KEY_BYTES: usize = 32;

/// Largest cost accepted from a backup file's header, which anyone can edit,
/// so a crafted file cannot use up the computer's memory or run for minutes.
const MAX_MEMORY_KIB: u32 = 256 * 1024;
const MAX_ITERATIONS: u32 = 16;
const MAX_PARALLELISM: u32 = 4;

/// Checks a new backup password: at least [`MIN_BACKUP_PASSWORD_CHARS`] and
/// at most [`MAX_PASSWORD_CHARS`] characters.
pub fn check_new_backup_password(password: &str) -> CoreResult<()> {
    let chars = password.chars().count();
    if chars < MIN_BACKUP_PASSWORD_CHARS {
        return Err(CoreError::PasswordTooShort {
            min: MIN_BACKUP_PASSWORD_CHARS,
        });
    }
    if chars > MAX_PASSWORD_CHARS {
        return Err(CoreError::PasswordTooLong {
            max: MAX_PASSWORD_CHARS,
        });
    }
    Ok(())
}

/// Derives the backup key from `password` and `salt` with Argon2id. The same
/// input always gives the same key. A cost beyond the app's limits is
/// refused before any memory is used.
pub fn derive_backup_key(
    password: &str,
    salt: &[u8; BACKUP_SALT_BYTES],
    cost: HashCost,
) -> CoreResult<Zeroizing<[u8; BACKUP_KEY_BYTES]>> {
    if cost.memory_kib > MAX_MEMORY_KIB
        || cost.iterations > MAX_ITERATIONS
        || cost.parallelism > MAX_PARALLELISM
    {
        return Err(CoreError::CredentialHashUnusable);
    }
    let mut key = Zeroizing::new([0u8; BACKUP_KEY_BYTES]);
    argon2(cost.params()?)
        .hash_password_into(password.as_bytes(), salt, key.as_mut_slice())
        .map_err(|_| CoreError::CredentialHashUnusable)?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: HashCost = HashCost::FAST_FOR_TESTS;

    #[test]
    fn the_password_needs_12_to_128_characters() {
        assert_eq!(
            check_new_backup_password("elevenchars"),
            Err(CoreError::PasswordTooShort { min: 12 })
        );
        assert_eq!(check_new_backup_password("twelve-chars"), Ok(()));
        // Characters are counted, not bytes.
        assert_eq!(check_new_backup_password(&"ñ".repeat(12)), Ok(()));
        assert_eq!(check_new_backup_password(&"a".repeat(128)), Ok(()));
        assert_eq!(
            check_new_backup_password(&"a".repeat(129)),
            Err(CoreError::PasswordTooLong { max: 128 })
        );
    }

    #[test]
    fn the_key_depends_on_the_password_the_salt_and_the_cost() {
        let salt = [7u8; BACKUP_SALT_BYTES];
        let key = derive_backup_key("synthetic backup", &salt, FAST).unwrap();
        assert_eq!(
            *key,
            *derive_backup_key("synthetic backup", &salt, FAST).unwrap()
        );
        assert_ne!(
            *key,
            *derive_backup_key("synthetic backuP", &salt, FAST).unwrap()
        );
        assert_ne!(
            *key,
            *derive_backup_key("synthetic backup", &[8; BACKUP_SALT_BYTES], FAST).unwrap()
        );
        let slower = HashCost {
            iterations: 2,
            ..FAST
        };
        assert_ne!(
            *key,
            *derive_backup_key("synthetic backup", &salt, slower).unwrap()
        );
    }

    #[test]
    fn a_crafted_cost_is_refused() {
        let salt = [0u8; BACKUP_SALT_BYTES];
        for cost in [
            HashCost {
                memory_kib: MAX_MEMORY_KIB + 1,
                ..FAST
            },
            HashCost {
                iterations: MAX_ITERATIONS + 1,
                ..FAST
            },
            HashCost {
                parallelism: MAX_PARALLELISM + 1,
                ..FAST
            },
            HashCost {
                memory_kib: 0,
                iterations: 0,
                parallelism: 0,
            },
        ] {
            assert!(derive_backup_key("synthetic backup", &salt, cost).is_err());
        }
    }

    #[test]
    fn the_app_cost_is_above_the_login_cost_and_within_the_limits() {
        let backup = HashCost::BACKUP;
        let login = HashCost::STANDARD;
        assert!(backup.memory_kib >= login.memory_kib && backup.iterations > login.iterations);
        assert!(backup.memory_kib <= MAX_MEMORY_KIB && backup.iterations <= MAX_ITERATIONS);
        assert!(backup.parallelism <= MAX_PARALLELISM);
    }
}
