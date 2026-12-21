//! The shared error type for business rules.
//!
//! Messages are written for the person using the app, in plain language.
//! They never contain the amount or text that caused the error, because
//! errors may be written to the technical log and money amounts must never
//! appear there (see `docs/dev/standards.md`).

/// An error returned by a business rule in `treasurer-core`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CoreError {
    /// A money calculation would go beyond the largest amount the app can
    /// hold. In practice this means the input is wrong.
    #[error("The amount is too large to record.")]
    AmountOverflow,

    /// Text could not be read as a peso amount.
    #[error("This is not a valid peso amount: {reason}.")]
    InvalidAmount {
        /// Why the text was refused, for example "use at most 2 decimal places".
        reason: &'static str,
    },

    /// A percentage is outside the allowed range.
    #[error("The percentage must be between 0% and 100%.")]
    InvalidPercentage,

    /// An amount cannot be split because no shares were given, or every
    /// share is zero.
    #[error("The amount cannot be split: at least one share must be greater than zero.")]
    InvalidAllocation,

    /// Text could not be read as a date.
    #[error("This is not a valid date. Use the format YYYY-MM-DD.")]
    InvalidDate,

    /// A new password is too short.
    #[error("The password must be at least {min} characters long.")]
    PasswordTooShort {
        /// The minimum number of characters.
        min: usize,
    },

    /// A new password is longer than the app accepts.
    #[error("The password must be at most {max} characters long.")]
    PasswordTooLong {
        /// The maximum number of characters.
        max: usize,
    },

    /// The new password is the same as the current one.
    #[error("The new password must be different from the current one.")]
    PasswordUnchanged,

    /// Text could not be read as a recovery code.
    #[error(
        "This is not a valid recovery code. It has 20 letters and digits, \
         printed in four groups of five."
    )]
    InvalidRecoveryCode,

    /// A saved password or recovery-code hash could not be read, or hashing
    /// failed. The secret itself is never part of the message.
    #[error("The password could not be checked. Ask an Administrator for help.")]
    CredentialHashUnusable,

    /// The operating system could not produce random numbers.
    #[error("The app could not create a secure random value. Try again.")]
    RandomUnavailable,

    /// A license, or a key for checking one, could not be read.
    #[error("The license is not valid: {reason}.")]
    LicenseInvalid {
        /// What is wrong, in plain language.
        reason: &'static str,
    },

    /// The license's signature does not match the key it is checked
    /// against: it was changed, or signed with another key.
    #[error("The license is not valid: its signature does not match.")]
    LicenseSignatureInvalid,

    /// The license's last valid day has passed.
    #[error("The license has expired.")]
    LicenseExpired,

    /// The license is not a development license. Before commercial
    /// licensing is built (Milestone 9), no other kind is accepted.
    #[error("This kind of license is not accepted by this version of the app.")]
    LicenseKindNotAccepted,

    /// A setting's value is not valid. Nothing was saved.
    #[error("The {setting} is not valid: {reason}.")]
    InvalidSetting {
        /// Which setting, for example "auto-lock time".
        setting: &'static str,
        /// Why, in plain language.
        reason: &'static str,
    },

    /// A barangay profile or signatory field is not valid.
    #[error("The {field} is not valid: {reason}.")]
    InvalidProfileField {
        /// Which field, for example "barangay name".
        field: &'static str,
        /// Why, in plain language.
        reason: &'static str,
    },

    /// A fund or account field is not valid (M1-11, M1-12). Nothing was
    /// saved.
    #[error("The {field} is not valid: {reason}. Nothing was changed.")]
    InvalidField {
        /// Which field, for example "fund code".
        field: &'static str,
        /// Why, in plain language.
        reason: &'static str,
    },

    /// A fiscal year is outside the years the app accepts.
    #[error("The fiscal year must be between {first} and {last}.")]
    InvalidFiscalYear {
        /// The earliest year accepted.
        first: i32,
        /// The latest year accepted (next year, in Philippine time).
        last: i32,
    },
}

/// Shorthand for results from business rules.
pub type CoreResult<T> = Result<T, CoreError>;

#[cfg(test)]
mod tests {
    use super::CoreError;

    #[test]
    fn messages_are_plain_language() {
        assert_eq!(
            CoreError::AmountOverflow.to_string(),
            "The amount is too large to record."
        );
        assert_eq!(
            CoreError::InvalidAmount {
                reason: "use at most 2 decimal places"
            }
            .to_string(),
            "This is not a valid peso amount: use at most 2 decimal places."
        );
        assert_eq!(
            CoreError::InvalidDate.to_string(),
            "This is not a valid date. Use the format YYYY-MM-DD."
        );
    }
}
