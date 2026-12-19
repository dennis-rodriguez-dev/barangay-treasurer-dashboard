//! Business rules for the Barangay Treasurer Dashboard.
//!
//! This crate holds every accounting and security rule: the money type,
//! posting, cashbook computation, permissions and feature checks. It has no
//! dependency on Tauri or the UI, so it can be tested on any platform and
//! reused by a future local-network edition.
//!
//! Modules are added milestone by milestone. M1-01 adds the money type, the
//! shared error type and the Philippine time helpers. M1-05 adds password
//! hashing, lockout and session rules ([`auth`]); M1-06 adds the four roles
//! and the permission matrix ([`permissions`]). M1-07 adds the feature
//! registry and entitlements ([`features`]) and development licenses
//! ([`license`]). M1-09 adds the menu registry ([`navigation`]), and M1-15 the dashboard
//! widget registry ([`dashboard`]).

pub mod auth;
pub mod dashboard;
pub mod dates;
pub mod error;
pub mod features;
pub mod license;
pub mod money;
pub mod navigation;
pub mod permissions;

pub use dashboard::{Widget, widgets_for};
pub use dates::{
    PH_OFFSET, format_iso_date, format_long_date, now_ph, parse_iso_date, ph_date_of, to_ph_time,
    today_ph,
};
pub use error::{CoreError, CoreResult};
pub use features::{Edition, Entitlements, Feature, FeatureKind};
pub use money::{FULL_PERCENT_BASIS_POINTS, Money};
pub use navigation::{Page, menu_for};
pub use permissions::{Permission, PermissionGroup, Role};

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
