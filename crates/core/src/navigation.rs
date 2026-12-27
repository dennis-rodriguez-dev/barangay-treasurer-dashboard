//! The menu registry (M1-09, decision 0008).
//!
//! Every page the sidebar can show is a [`Page`], fixed in code like
//! [`Feature`] and [`Permission`], with the feature that must be on and the
//! permission the role must hold. [`menu_for`] decides which pages a user
//! sees from the compiled matrix ([`Role::allows`]) and the entitlements, so
//! the UI never decides it. Hiding a page is a convenience: every command
//! behind it is still checked by the command guard.
//!
//! Each later task adds its own page here, with its feature and permission,
//! when its screen is built. Pages that do not exist yet are not listed.

use crate::features::{Entitlements, Feature};
use crate::permissions::{Permission, Role};

/// A page the sidebar can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Page {
    /// The landing page after login (its widgets come in M1-15).
    Dashboard,
    /// Official receipts and their booklets (M2, Treasurer).
    Collections,
    /// Deposits, opening balances and bank accounts (M3, Treasurer).
    Deposits,
    /// Cash in treasury and cash in bank (M3, Treasurer and Administrator).
    Cashbook,
    /// Annual budgets (M5, Treasurer; the Administrator reads).
    Budget,
    /// Vouchers and the check register (M6, Treasurer; the Administrator
    /// reads).
    Disbursements,
    /// The suppliers directory (M6, Treasurer).
    Suppliers,
    /// Fiscal years and their 12 accounting periods (M1-10, Treasurer).
    FiscalYears,
    /// Funds and the standard fund template (M1-11, Treasurer).
    Funds,
    /// The flat chart of accounts (M1-12, Treasurer).
    ChartOfAccounts,
    /// User accounts and password resets (M1-13, Administrator).
    Users,
    /// The read-only audit log viewer (M1-13, Administrator and Treasurer).
    AuditLog,
    /// Encrypted backup files (M4, Administrator and Treasurer).
    Backup,
    /// System settings: barangay profile, signatories, security, numbering
    /// and display (M1-10, Administrator).
    Settings,
    /// The app version and license note (M1-13, every signed-in user).
    About,
    /// A page that shows every UI component. Compiled into debug builds
    /// only, behind the debug-only test feature, so a release build never
    /// contains it.
    #[cfg(debug_assertions)]
    ComponentGallery,
}

impl Page {
    /// Every page in this build, in menu order.
    pub const ALL: &'static [Page] = &[
        Page::Dashboard,
        Page::Collections,
        Page::Deposits,
        Page::Cashbook,
        Page::Budget,
        Page::Disbursements,
        Page::Suppliers,
        Page::FiscalYears,
        Page::Funds,
        Page::ChartOfAccounts,
        Page::Users,
        Page::AuditLog,
        Page::Backup,
        Page::Settings,
        Page::About,
        #[cfg(debug_assertions)]
        Page::ComponentGallery,
    ];

    /// The route key the UI uses, lowercase words joined by `-`.
    pub const fn key(self) -> &'static str {
        match self {
            Page::Dashboard => "dashboard",
            Page::Collections => "collections",
            Page::Deposits => "deposits",
            Page::Cashbook => "cashbook",
            Page::Budget => "budget",
            Page::Disbursements => "disbursements",
            Page::Suppliers => "suppliers",
            Page::FiscalYears => "fiscal-years",
            Page::Funds => "funds",
            Page::ChartOfAccounts => "chart-of-accounts",
            Page::Users => "users",
            Page::AuditLog => "audit-log",
            Page::Backup => "backup",
            Page::Settings => "settings",
            Page::About => "about",
            #[cfg(debug_assertions)]
            Page::ComponentGallery => "component-gallery",
        }
    }

    /// The label shown in the sidebar.
    pub const fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Collections => "Collections",
            Page::Deposits => "Deposits",
            Page::Cashbook => "Cashbook",
            Page::Budget => "Budget",
            Page::Disbursements => "Disbursements",
            Page::Suppliers => "Suppliers",
            Page::FiscalYears => "Fiscal years",
            Page::Funds => "Funds",
            Page::ChartOfAccounts => "Chart of accounts",
            Page::Users => "Users",
            Page::AuditLog => "Audit log",
            Page::Backup => "Backup",
            Page::Settings => "Settings",
            Page::About => "About",
            #[cfg(debug_assertions)]
            Page::ComponentGallery => "Component gallery (development)",
        }
    }

    /// The feature that must be on.
    pub const fn feature(self) -> Feature {
        match self {
            Page::Dashboard => Feature::DashboardOverview,
            Page::Collections => Feature::CollectionsReceipts,
            Page::Deposits | Page::Cashbook => Feature::CashbookComputation,
            Page::Budget => Feature::BudgetMonitoring,
            Page::Disbursements => Feature::DisbursementsMonitoring,
            Page::Suppliers => Feature::SuppliersDirectory,
            // Fiscal years are financial set-up, so they follow the license
            // like funds (decision 0010).
            Page::FiscalYears => Feature::FundsMonitoring,
            Page::Funds | Page::ChartOfAccounts => Feature::FundsMonitoring,
            // Settings opens with its Security tab's platform feature, so
            // system configuration stays reachable whatever the license
            // state (decision 0010).
            // Users and the audit log are part of the security platform
            // feature, so accounts and the record of changes stay reachable
            // whatever the license state (decision 0010).
            Page::Settings | Page::Users | Page::AuditLog => Feature::LocalPasswordSecurity,
            Page::Backup => Feature::BackupRestore,
            // About shows the license note, so it follows the license
            // platform feature, which is always on.
            Page::About => Feature::LicenseActivation,
            #[cfg(debug_assertions)]
            Page::ComponentGallery => Feature::TestSampleFeature,
        }
    }

    /// The permission the role must hold, if any.
    pub const fn permission(self) -> Option<Permission> {
        match self {
            Page::Dashboard => Some(Permission::DashboardView),
            Page::Collections => Some(Permission::CollectionsPost),
            Page::Deposits => Some(Permission::DepositsPost),
            Page::Cashbook | Page::Budget | Page::Disbursements => Some(Permission::ReportsView),
            Page::Suppliers => Some(Permission::SuppliersManage),
            Page::FiscalYears => Some(Permission::FiscalYearsManage),
            Page::Funds => Some(Permission::FundsManage),
            Page::ChartOfAccounts => Some(Permission::AccountsManage),
            Page::Users => Some(Permission::UsersManage),
            Page::AuditLog => Some(Permission::AuditView),
            Page::Backup => Some(Permission::BackupCreate),
            Page::Settings => Some(Permission::SettingsManage),
            Page::About => None,
            #[cfg(debug_assertions)]
            Page::ComponentGallery => None,
        }
    }

    /// `true` if `role` may see this page with these entitlements.
    pub fn is_visible(self, role: Role, entitlements: &Entitlements) -> bool {
        entitlements.is_enabled(self.feature())
            && self
                .permission()
                .is_none_or(|permission| role.allows(permission))
    }

    /// The page with this key, if this build has it.
    pub fn from_key(key: &str) -> Option<Page> {
        Page::ALL.iter().copied().find(|page| page.key() == key)
    }
}

/// The pages `role` sees with `entitlements`, in menu order.
pub fn menu_for(role: Role, entitlements: &Entitlements) -> Vec<Page> {
    Page::ALL
        .iter()
        .copied()
        .filter(|page| page.is_visible(role, entitlements))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Edition;

    fn configurations() -> [Entitlements; 3] {
        [
            Entitlements::platform_only(),
            Entitlements::for_edition(Edition::Standard),
            Entitlements::for_edition(Edition::Standard).with_all_switched_on(),
        ]
    }

    #[test]
    fn keys_are_unique_and_round_trip() {
        let mut keys: Vec<&str> = Page::ALL.iter().map(|page| page.key()).collect();
        for key in &keys {
            assert!(
                !key.is_empty()
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "{key}"
            );
        }
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Page::ALL.len());
        for page in Page::ALL {
            assert_eq!(Page::from_key(page.key()), Some(*page));
            assert!(!page.label().is_empty());
        }
        assert_eq!(Page::from_key("no-such-page"), None);
    }

    #[test]
    fn every_role_sees_exactly_what_the_matrix_and_features_allow() {
        for entitlements in configurations() {
            for role in Role::ALL {
                let menu = menu_for(role, &entitlements);
                for page in Page::ALL {
                    let expected = entitlements.is_enabled(page.feature())
                        && page.permission().is_none_or(|p| role.allows(p));
                    assert_eq!(menu.contains(page), expected, "{role:?} {page:?}");
                }
            }
        }
    }

    #[test]
    fn every_role_sees_the_dashboard_with_the_standard_edition() {
        let standard = Entitlements::for_edition(Edition::Standard);
        for role in Role::ALL {
            assert_eq!(menu_for(role, &standard).first(), Some(&Page::Dashboard));
        }
    }

    #[test]
    fn a_page_is_hidden_when_its_feature_is_off() {
        // Without a license only platform features are on, so only system
        // configuration, the audit log and About remain.
        let platform_only = Entitlements::platform_only();
        for role in Role::ALL {
            let expected: Vec<Page> = match role {
                Role::Administrator => {
                    vec![Page::Users, Page::AuditLog, Page::Settings, Page::About]
                }
                Role::Treasurer => vec![Page::AuditLog, Page::About],
                Role::Encoder | Role::Viewer => vec![Page::About],
            };
            assert_eq!(menu_for(role, &platform_only), expected, "{role:?}");
        }
    }

    #[test]
    fn each_page_is_for_the_roles_its_permission_names() {
        let standard = Entitlements::for_edition(Edition::Standard);
        for role in Role::ALL {
            let menu = menu_for(role, &standard);
            assert_eq!(
                menu.contains(&Page::Settings),
                role == Role::Administrator,
                "{role:?}"
            );
            // The Encoder holds collections.post, deposits.post and
            // suppliers.manage too, but no account can be given that role
            // (decision 0011).
            assert_eq!(
                menu.contains(&Page::Collections),
                matches!(role, Role::Treasurer | Role::Encoder),
                "{role:?}"
            );
            assert_eq!(
                menu.contains(&Page::Deposits),
                matches!(role, Role::Treasurer | Role::Encoder),
                "{role:?}"
            );
            // Everyone who may see reports; only the Administrator and the
            // Treasurer can be given an account.
            assert!(menu.contains(&Page::Cashbook), "{role:?}");
            assert!(menu.contains(&Page::Budget), "{role:?}");
            assert!(menu.contains(&Page::Disbursements), "{role:?}");
            assert_eq!(
                menu.contains(&Page::Suppliers),
                matches!(role, Role::Treasurer | Role::Encoder),
                "{role:?}"
            );
            assert_eq!(
                menu.contains(&Page::FiscalYears),
                role == Role::Treasurer,
                "{role:?}"
            );
            assert_eq!(
                menu.contains(&Page::Funds),
                role == Role::Treasurer,
                "{role:?}"
            );
            assert_eq!(
                menu.contains(&Page::ChartOfAccounts),
                role == Role::Treasurer,
                "{role:?}"
            );
            assert_eq!(
                menu.contains(&Page::Users),
                role == Role::Administrator,
                "{role:?}"
            );
            assert_eq!(
                menu.contains(&Page::AuditLog),
                matches!(role, Role::Administrator | Role::Treasurer),
                "{role:?}"
            );
            // The Encoder holds backup.create too (decision 0006).
            assert_eq!(
                menu.contains(&Page::Backup),
                role != Role::Viewer,
                "{role:?}"
            );
            assert!(menu.contains(&Page::About), "{role:?}");
        }
    }

    #[cfg(debug_assertions)]
    #[test]
    fn the_gallery_follows_the_test_feature_switch() {
        let off = Entitlements::for_edition(Edition::Standard);
        let on = off.clone().with_all_switched_on();
        for role in Role::ALL {
            assert!(!menu_for(role, &off).contains(&Page::ComponentGallery));
            assert!(menu_for(role, &on).contains(&Page::ComponentGallery));
        }
    }

    #[test]
    fn menu_order_follows_the_registry() {
        let all_on = Entitlements::for_edition(Edition::Standard).with_all_switched_on();
        let menu = menu_for(Role::Administrator, &all_on);
        let positions: Vec<usize> = menu
            .iter()
            .filter_map(|page| Page::ALL.iter().position(|p| p == page))
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
