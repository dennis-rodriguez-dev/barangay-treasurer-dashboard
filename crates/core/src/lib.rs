//! Business rules for the Barangay Treasurer Dashboard.
//!
//! This crate holds every accounting and security rule: the money type,
//! posting, cashbook computation, permissions and feature checks. It has no
//! dependency on Tauri or the UI, so it can be tested on any platform and
//! reused by a future local-network edition.
//!
//! Modules are added milestone by milestone, starting with the money type in
//! task M1-01.

/// Version of the business-rules crate, taken from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn crate_version_is_set() {
        assert!(!VERSION.is_empty());
    }
}
