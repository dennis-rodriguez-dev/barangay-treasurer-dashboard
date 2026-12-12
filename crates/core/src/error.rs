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
