//! The four fixed roles and the permission matrix (M1-06, decision 0006).
//!
//! The matrix comes from the approved planning document (section 6, "User
//! roles and permissions"), with the Administrator and Treasurer separated as
//! approved on 2026-12-12:
//!
//! - The **Administrator** handles system administration only: settings,
//!   users and roles, the license and restoring backups. The Administrator
//!   never records financial transactions and never manages funds, the chart
//!   of accounts, fiscal years or periods. The one approved exception is
//!   reopening a closed month ([`Permission::PeriodsReopen`]), so the person
//!   who closed it cannot reopen it alone.
//! - The **Treasurer** handles financial management: funds, the chart of
//!   accounts, fiscal years and periods, and every financial operation. The
//!   Treasurer also holds every Encoder permission, so one person never needs
//!   to switch accounts to encode.
//! - The **Encoder** and **Viewer** are as in the planning document.
//!
//! This compiled matrix is the only thing used to decide what a role may do.
//! The `role_permissions` table (migration 0002) holds a copy for display and
//! is checked against this matrix; editing the table cannot grant anything.

use std::fmt;

/// One of the four fixed roles. Custom roles are not in version 1.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    /// System administration: users, settings, license, restore.
    Administrator,
    /// Financial management: funds, accounts, periods and all transactions.
    Treasurer,
    /// Data entry: receipts, vouchers, property and suppliers.
    Encoder,
    /// Read-only: dashboard, reports and exports.
    Viewer,
}

impl Role {
    /// Every role, in display order.
    pub const ALL: [Role; 4] = [
        Role::Administrator,
        Role::Treasurer,
        Role::Encoder,
        Role::Viewer,
    ];

    /// The roles an account can be given in the standard product
    /// (decision 0011). The Encoder and Viewer stay in the matrix so an
    /// existing account keeps working, but no account can be given them.
    pub const ASSIGNABLE: [Role; 2] = [Role::Administrator, Role::Treasurer];

    /// `true` if an account can be given this role (decision 0011).
    pub fn is_assignable(self) -> bool {
        Role::ASSIGNABLE.contains(&self)
    }

    /// The key stored in the `roles` table.
    pub const fn key(self) -> &'static str {
        match self {
            Role::Administrator => "administrator",
            Role::Treasurer => "treasurer",
            Role::Encoder => "encoder",
            Role::Viewer => "viewer",
        }
    }

    /// The role with this key, if any.
    pub fn from_key(key: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|role| role.key() == key)
    }

    /// The name shown to users.
    pub const fn name(self) -> &'static str {
        match self {
            Role::Administrator => "Administrator",
            Role::Treasurer => "Treasurer",
            Role::Encoder => "Encoder",
            Role::Viewer => "Viewer",
        }
    }

    /// `true` if this role may do `permission`.
    pub fn allows(self, permission: Permission) -> bool {
        MATRIX
            .iter()
            .find(|(entry, _)| *entry == permission)
            .is_some_and(|(_, roles)| roles.contains(&self))
    }

    /// Every permission this role holds, in the order of [`Permission::ALL`].
    pub fn permissions(self) -> Vec<Permission> {
        Permission::ALL
            .into_iter()
            .filter(|permission| self.allows(*permission))
            .collect()
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Which kind of work a permission belongs to, used to keep system
/// administration and financial management apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionGroup {
    /// Configuring and running the system: users, settings, license, restore.
    SystemAdministration,
    /// Financial data and operations: transactions, funds, accounts, periods.
    FinancialManagement,
    /// Looking at and copying data out: dashboard, reports, export, backup,
    /// audit log.
    Shared,
}

/// A permission key, `module.action`. The list is fixed in code so a typo
/// cannot compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Permission {
    /// See the dashboard.
    DashboardView,
    /// See and print reports.
    ReportsView,
    /// Record and post official receipts.
    CollectionsPost,
    /// Record and post deposits.
    DepositsPost,
    /// Record and post disbursement vouchers.
    DisbursementsPost,
    /// Record and post checks.
    ChecksPost,
    /// Cancel a posted entry.
    TransactionsCancel,
    /// Reverse a posted entry.
    TransactionsReverse,
    /// Reconcile bank records.
    BankReconcile,
    /// Set up and adjust the budget.
    BudgetManage,
    /// Manage inventory.
    InventoryManage,
    /// Manage property.
    PropertyManage,
    /// Manage the suppliers directory.
    SuppliersManage,
    /// Manage funds and their configuration.
    FundsManage,
    /// Manage the chart of accounts.
    AccountsManage,
    /// Manage fiscal years and their accounting periods.
    FiscalYearsManage,
    /// Close an accounting month.
    PeriodsClose,
    /// Reopen a closed accounting month.
    PeriodsReopen,
    /// Export to Excel.
    ExportsExcel,
    /// Manage user accounts and role assignments.
    UsersManage,
    /// Manage system configuration and application settings.
    SettingsManage,
    /// Install or change the license.
    LicenseManage,
    /// Restore a backup.
    BackupRestore,
    /// Make a backup now.
    BackupCreate,
    /// Read the audit log.
    AuditView,
}

impl Permission {
    /// Every permission, in display order.
    pub const ALL: [Permission; 25] = [
        Permission::DashboardView,
        Permission::ReportsView,
        Permission::CollectionsPost,
        Permission::DepositsPost,
        Permission::DisbursementsPost,
        Permission::ChecksPost,
        Permission::TransactionsCancel,
        Permission::TransactionsReverse,
        Permission::BankReconcile,
        Permission::BudgetManage,
        Permission::InventoryManage,
        Permission::PropertyManage,
        Permission::SuppliersManage,
        Permission::FundsManage,
        Permission::AccountsManage,
        Permission::FiscalYearsManage,
        Permission::PeriodsClose,
        Permission::PeriodsReopen,
        Permission::ExportsExcel,
        Permission::UsersManage,
        Permission::SettingsManage,
        Permission::LicenseManage,
        Permission::BackupRestore,
        Permission::BackupCreate,
        Permission::AuditView,
    ];

    /// The key, `module.action`, as stored in `role_permissions`.
    pub const fn key(self) -> &'static str {
        match self {
            Permission::DashboardView => "dashboard.view",
            Permission::ReportsView => "reports.view",
            Permission::CollectionsPost => "collections.post",
            Permission::DepositsPost => "deposits.post",
            Permission::DisbursementsPost => "disbursements.post",
            Permission::ChecksPost => "checks.post",
            Permission::TransactionsCancel => "transactions.cancel",
            Permission::TransactionsReverse => "transactions.reverse",
            Permission::BankReconcile => "bank.reconcile",
            Permission::BudgetManage => "budget.manage",
            Permission::InventoryManage => "inventory.manage",
            Permission::PropertyManage => "property.manage",
            Permission::SuppliersManage => "suppliers.manage",
            Permission::FundsManage => "funds.manage",
            Permission::AccountsManage => "accounts.manage",
            Permission::FiscalYearsManage => "fiscal_years.manage",
            Permission::PeriodsClose => "periods.close",
            Permission::PeriodsReopen => "periods.reopen",
            Permission::ExportsExcel => "exports.excel",
            Permission::UsersManage => "users.manage",
            Permission::SettingsManage => "settings.manage",
            Permission::LicenseManage => "license.manage",
            Permission::BackupRestore => "backup.restore",
            Permission::BackupCreate => "backup.create",
            Permission::AuditView => "audit.view",
        }
    }

    /// The permission with this key, if any.
    pub fn from_key(key: &str) -> Option<Permission> {
        Permission::ALL
            .into_iter()
            .find(|permission| permission.key() == key)
    }

    /// Whether this is system administration, financial management or shared.
    pub const fn group(self) -> PermissionGroup {
        match self {
            Permission::UsersManage
            | Permission::SettingsManage
            | Permission::LicenseManage
            | Permission::BackupRestore => PermissionGroup::SystemAdministration,
            Permission::DashboardView
            | Permission::ReportsView
            | Permission::ExportsExcel
            | Permission::BackupCreate
            | Permission::AuditView => PermissionGroup::Shared,
            Permission::CollectionsPost
            | Permission::DepositsPost
            | Permission::DisbursementsPost
            | Permission::ChecksPost
            | Permission::TransactionsCancel
            | Permission::TransactionsReverse
            | Permission::BankReconcile
            | Permission::BudgetManage
            | Permission::InventoryManage
            | Permission::PropertyManage
            | Permission::SuppliersManage
            | Permission::FundsManage
            | Permission::AccountsManage
            | Permission::FiscalYearsManage
            | Permission::PeriodsClose
            | Permission::PeriodsReopen => PermissionGroup::FinancialManagement,
        }
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// The only financial-management permission the Administrator holds, as
/// approved: reopening a closed month is a control, so the Treasurer who
/// closed a month cannot reopen it alone.
pub const ADMINISTRATOR_FINANCIAL_EXCEPTIONS: [Permission; 1] = [Permission::PeriodsReopen];

const A: Role = Role::Administrator;
const T: Role = Role::Treasurer;
const E: Role = Role::Encoder;
const V: Role = Role::Viewer;

/// The permission matrix: which roles hold each permission.
const MATRIX: [(Permission, &[Role]); 25] = [
    // Dashboard and reports: everyone.
    (Permission::DashboardView, &[A, T, E, V]),
    (Permission::ReportsView, &[A, T, E, V]),
    // Encode ORs, deposits, DVs, checks: Treasurer and Encoder.
    (Permission::CollectionsPost, &[T, E]),
    (Permission::DepositsPost, &[T, E]),
    (Permission::DisbursementsPost, &[T, E]),
    (Permission::ChecksPost, &[T, E]),
    // Cancel or reverse posted entries; bank; budget: Treasurer.
    (Permission::TransactionsCancel, &[T]),
    (Permission::TransactionsReverse, &[T]),
    (Permission::BankReconcile, &[T]),
    (Permission::BudgetManage, &[T]),
    // Inventory, property, suppliers: Treasurer and Encoder.
    (Permission::InventoryManage, &[T, E]),
    (Permission::PropertyManage, &[T, E]),
    (Permission::SuppliersManage, &[T, E]),
    // Funds, chart of accounts, fiscal years and periods: Treasurer.
    (Permission::FundsManage, &[T]),
    (Permission::AccountsManage, &[T]),
    (Permission::FiscalYearsManage, &[T]),
    // Close a month: Treasurer. Reopen: Administrator only.
    (Permission::PeriodsClose, &[T]),
    (Permission::PeriodsReopen, &[A]),
    // Excel export: everyone.
    (Permission::ExportsExcel, &[A, T, E, V]),
    // Users, settings, license, restore: Administrator.
    (Permission::UsersManage, &[A]),
    (Permission::SettingsManage, &[A]),
    (Permission::LicenseManage, &[A]),
    (Permission::BackupRestore, &[A]),
    // Backup now: everyone except the Viewer.
    (Permission::BackupCreate, &[A, T, E]),
    // View audit log: Administrator and Treasurer.
    (Permission::AuditView, &[A, T]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_administrator_and_treasurer_are_assignable() {
        for role in Role::ALL {
            assert_eq!(
                role.is_assignable(),
                matches!(role, Role::Administrator | Role::Treasurer),
                "{role:?}"
            );
        }
    }

    #[test]
    fn every_permission_is_in_the_matrix_exactly_once() {
        for permission in Permission::ALL {
            let rows = MATRIX.iter().filter(|(p, _)| *p == permission).count();
            assert_eq!(rows, 1, "{permission}");
        }
        assert_eq!(MATRIX.len(), Permission::ALL.len());
    }

    #[test]
    fn keys_are_module_action_and_unique() {
        let mut keys: Vec<&str> = Permission::ALL.iter().map(|p| p.key()).collect();
        for key in &keys {
            let (module, action) = key.split_once('.').unwrap_or_default();
            let word = |text: &str| {
                !text.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
            };
            assert!(word(module) && word(action), "{key}");
        }
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Permission::ALL.len());
    }

    #[test]
    fn keys_round_trip() {
        for permission in Permission::ALL {
            assert_eq!(Permission::from_key(permission.key()), Some(permission));
        }
        for role in Role::ALL {
            assert_eq!(Role::from_key(role.key()), Some(role));
        }
        assert_eq!(Permission::from_key("collections.delete"), None);
        assert_eq!(Role::from_key("superuser"), None);
    }

    #[test]
    fn administrator_has_no_financial_management_except_reopening() {
        let financial: Vec<Permission> = Role::Administrator
            .permissions()
            .into_iter()
            .filter(|p| p.group() == PermissionGroup::FinancialManagement)
            .collect();
        assert_eq!(financial, ADMINISTRATOR_FINANCIAL_EXCEPTIONS);
    }

    #[test]
    fn treasurer_has_no_system_administration() {
        assert!(
            Role::Treasurer
                .permissions()
                .iter()
                .all(|p| p.group() != PermissionGroup::SystemAdministration)
        );
    }

    #[test]
    fn treasurer_holds_every_encoder_permission() {
        for permission in Role::Encoder.permissions() {
            assert!(Role::Treasurer.allows(permission), "{permission}");
        }
    }
}
