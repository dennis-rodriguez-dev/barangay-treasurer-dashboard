//! Temporary passwords for an Administrator's password reset (M1-13,
//! decision 0011).
//!
//! When the Administrator resets another account's password, the app makes
//! the new password itself: 12 random characters from the recovery-code
//! alphabet (no I, L, O or U), about 60 bits. It is shown once to the
//! Administrator, who hands it over in person. Only its Argon2id hash is
//! stored, and the account must choose its own password at the next login.

use std::fmt;

use zeroize::Zeroizing;

use super::recovery_code::random_characters;
use crate::error::CoreResult;

/// Characters in a temporary password.
pub const TEMPORARY_PASSWORD_CHARS: usize = 12;

/// A temporary password. Wiped from memory when dropped, and never shown by
/// `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct TemporaryPassword(Zeroizing<String>);

impl TemporaryPassword {
    /// A new random temporary password.
    pub fn generate() -> CoreResult<Self> {
        random_characters(TEMPORARY_PASSWORD_CHARS).map(Self)
    }

    /// The password, exactly as it must be typed.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for TemporaryPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TemporaryPassword(<hidden>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::check_new_password;

    #[test]
    fn temporary_passwords_are_random_and_meet_the_password_rules() {
        let first = TemporaryPassword::generate().unwrap();
        assert_eq!(first.as_str().chars().count(), TEMPORARY_PASSWORD_CHARS);
        assert!(
            first
                .as_str()
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        );
        assert_eq!(check_new_password(first.as_str()), Ok(()));
        assert_ne!(first, TemporaryPassword::generate().unwrap());
    }

    #[test]
    fn debug_never_shows_the_password() {
        let password = TemporaryPassword::generate().unwrap();
        assert_eq!(format!("{password:?}"), "TemporaryPassword(<hidden>)");
    }
}
