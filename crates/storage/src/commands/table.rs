//! The command table (M1-08): every command the UI can call, with what it
//! needs. A command's access is written here only. A test checks that the
//! Tauri shell registers exactly these commands, and that the public list
//! does not grow without a test change.

use treasurer_core::{Feature, Permission};

use super::guard::{Access, CommandSpec};

/// Startup database status. Public: it is shown before anyone logs in, and
/// holds no records.
pub const GET_DATABASE_STATUS: CommandSpec = CommandSpec {
    name: "get_database_status",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// Log in. Public by nature.
pub const LOGIN: CommandSpec = CommandSpec {
    name: "login",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// Reset a forgotten Administrator password with the recovery code. Public
/// by nature: the Administrator cannot log in.
pub const RESET_PASSWORD_WITH_RECOVERY_CODE: CommandSpec = CommandSpec {
    name: "reset_password_with_recovery_code",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// First-run setup (M1-14, decision 0014): saves the barangay profile and
/// creates the first Administrator, then signs them in. Public by nature:
/// no account exists yet. Refused inside its write once any Administrator
/// exists.
pub const COMPLETE_FIRST_RUN_SETUP: CommandSpec = CommandSpec {
    name: "complete_first_run_setup",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// The signed-in session: user, permissions, features. Reading it is not
/// activity.
pub const GET_SESSION: CommandSpec = CommandSpec {
    name: "get_session",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// Log out.
pub const LOGOUT: CommandSpec = CommandSpec {
    name: "logout",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// Lock the screen (the lock button).
pub const LOCK: CommandSpec = CommandSpec {
    name: "lock",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// Change one's own password.
pub const CHANGE_PASSWORD: CommandSpec = CommandSpec {
    name: "change_password",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// Record real keyboard or mouse input in the UI, postponing the auto-lock
/// (M1-09, decision 0008). The UI calls it at most once a minute and never
/// from a timer. It reads and changes no data, so a user who must change
/// the password may run it while typing the new one.
pub const RECORD_ACTIVITY: CommandSpec = CommandSpec {
    name: "record_activity",
    access: Access::SignedIn {
        feature: Feature::LocalPasswordSecurity,
    },
    counts_as_activity: true,
    allowed_before_password_change: true,
};

/// The dashboard: today's date and the widgets this user sees (M1-15,
/// decision 0009). Opening or refreshing it is not activity, so a dashboard
/// left open still locks. It changes nothing, so it works in a read-only
/// session.
pub const GET_DASHBOARD: CommandSpec = CommandSpec {
    name: "get_dashboard",
    access: Access::Permitted {
        feature: Feature::DashboardOverview,
        permission: Permission::DashboardView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Turn an optional feature on or off (system configuration).
pub const SET_FEATURE_ENABLED: CommandSpec = CommandSpec {
    name: "set_feature_enabled",
    access: Access::Permitted {
        feature: Feature::LicenseActivation,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The Barangay profile, Signatories, Numbering and Display tabs (M1-10,
/// decision 0010). System configuration (`settings.manage`) under the
/// platform feature `offline.support`, so it stays reachable whatever the
/// license state. Reading is not activity.
pub const GET_SETTINGS: CommandSpec = CommandSpec {
    name: "get_settings",
    access: Access::Permitted {
        feature: Feature::OfflineSupport,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Save the barangay's name and location (the first save creates the
/// profile).
pub const SAVE_BARANGAY_PROFILE: CommandSpec = CommandSpec {
    name: "save_barangay_profile",
    access: Access::Permitted {
        feature: Feature::OfflineSupport,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Save the Punong Barangay's and the Barangay Treasurer's names.
pub const SAVE_SIGNATORIES: CommandSpec = CommandSpec {
    name: "save_signatories",
    access: Access::Permitted {
        feature: Feature::OfflineSupport,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Save the provisional RCD and DV number patterns.
pub const SAVE_NUMBERING: CommandSpec = CommandSpec {
    name: "save_numbering",
    access: Access::Permitted {
        feature: Feature::OfflineSupport,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Save the text size.
pub const SAVE_DISPLAY: CommandSpec = CommandSpec {
    name: "save_display",
    access: Access::Permitted {
        feature: Feature::OfflineSupport,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The Security tab: the auto-lock time and the fixed lockout rule
/// (`settings.manage` under `security.local_password`, decision 0010).
pub const GET_SECURITY_SETTINGS: CommandSpec = CommandSpec {
    name: "get_security_settings",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Save the auto-lock time. It applies from the next sign-in.
pub const SAVE_SECURITY_SETTINGS: CommandSpec = CommandSpec {
    name: "save_security_settings",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::SettingsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Fiscal years and their periods (M1-10): financial set-up
/// (`fiscal_years.manage`, the Treasurer) under `funds.monitoring`.
pub const LIST_FISCAL_YEARS: CommandSpec = CommandSpec {
    name: "list_fiscal_years",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::FiscalYearsManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Create a fiscal year with its 12 open periods.
pub const CREATE_FISCAL_YEAR: CommandSpec = CommandSpec {
    name: "create_fiscal_year",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::FiscalYearsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Funds (M1-11): financial set-up (`funds.manage`, the Treasurer) under
/// `funds.monitoring` (decision 0013).
pub const LIST_FUNDS: CommandSpec = CommandSpec {
    name: "list_funds",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::FundsManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Add a fund.
pub const CREATE_FUND: CommandSpec = CommandSpec {
    name: "create_fund",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::FundsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Edit a fund's code (while unused), name and percentage.
pub const UPDATE_FUND: CommandSpec = CommandSpec {
    name: "update_fund",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::FundsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Deactivate or reactivate a fund. There is no delete.
pub const SET_FUND_ACTIVE: CommandSpec = CommandSpec {
    name: "set_fund_active",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::FundsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Add the missing standard template funds.
pub const LOAD_FUND_TEMPLATE: CommandSpec = CommandSpec {
    name: "load_fund_template",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::FundsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Chart of accounts (M1-12): financial set-up (`accounts.manage`, the
/// Treasurer) under `funds.monitoring` (decision 0013). Search by code or
/// title.
pub const LIST_ACCOUNTS: CommandSpec = CommandSpec {
    name: "list_accounts",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::AccountsManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Add an account.
pub const CREATE_ACCOUNT: CommandSpec = CommandSpec {
    name: "create_account",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::AccountsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Edit an account's title, and its code and class while unused.
pub const UPDATE_ACCOUNT: CommandSpec = CommandSpec {
    name: "update_account",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::AccountsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Deactivate or reactivate an account. There is no delete.
pub const SET_ACCOUNT_ACTIVE: CommandSpec = CommandSpec {
    name: "set_account_active",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::AccountsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Add the missing accounts of the bundled standard list.
pub const LOAD_ACCOUNT_SEED: CommandSpec = CommandSpec {
    name: "load_account_seed",
    access: Access::Permitted {
        feature: Feature::FundsMonitoring,
        permission: Permission::AccountsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// What the Budget page offers (M5-03). Whoever sees reports reads budgets; only
/// `budget.manage` changes them (decision 0020).
pub const GET_BUDGET_FORM: CommandSpec = CommandSpec {
    name: "get_budget_form",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// What is appropriated in a fiscal year.
pub const GET_BUDGET: CommandSpec = CommandSpec {
    name: "get_budget",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// The Statement of Appropriations, Obligations and Balances (M5-06).
pub const GET_SAOB: CommandSpec = CommandSpec {
    name: "get_saob",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One budget with its items.
pub const GET_BUDGET_ENTRY: CommandSpec = CommandSpec {
    name: "get_budget_entry",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Starts the draft of a year's annual budget (M5-02).
pub const START_ANNUAL_BUDGET: CommandSpec = CommandSpec {
    name: "start_annual_budget",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Starts the draft of a supplemental budget (M5-04).
pub const START_SUPPLEMENTAL_BUDGET: CommandSpec = CommandSpec {
    name: "start_supplemental_budget",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Marks a posted item as continuing, or takes the mark away (M5-05).
pub const SET_BUDGET_ITEM_CONTINUING: CommandSpec = CommandSpec {
    name: "set_budget_item_continuing",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Starts a draft with the items of a cancelled budget.
pub const COPY_CANCELLED_BUDGET: CommandSpec = CommandSpec {
    name: "copy_cancelled_budget",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Saves a draft's ordinance number and date.
pub const SAVE_BUDGET_ORDINANCE: CommandSpec = CommandSpec {
    name: "save_budget_ordinance",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Adds an item to a draft, or replaces one.
pub const SAVE_BUDGET_ITEM: CommandSpec = CommandSpec {
    name: "save_budget_item",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Takes an item out of a draft.
pub const REMOVE_BUDGET_ITEM: CommandSpec = CommandSpec {
    name: "remove_budget_item",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Removes a draft. Only a draft can be removed.
pub const DISCARD_BUDGET_DRAFT: CommandSpec = CommandSpec {
    name: "discard_budget_draft",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Checks that a draft can be posted and adds it up. Saves nothing.
pub const PREVIEW_BUDGET: CommandSpec = CommandSpec {
    name: "preview_budget",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Posts a draft.
pub const POST_BUDGET: CommandSpec = CommandSpec {
    name: "post_budget",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Cancels a posted budget, with a reason.
pub const CANCEL_BUDGET: CommandSpec = CommandSpec {
    name: "cancel_budget",
    access: Access::Permitted {
        feature: Feature::BudgetMonitoring,
        permission: Permission::BudgetManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// What the voucher form offers for a date (M6-04).
pub const GET_VOUCHER_FORM: CommandSpec = CommandSpec {
    name: "get_voucher_form",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::DisbursementsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Search the vouchers. The Administrator reads them too.
pub const LIST_VOUCHERS: CommandSpec = CommandSpec {
    name: "list_vouchers",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Check a voucher and add it up, without saving it.
pub const PREVIEW_VOUCHER: CommandSpec = CommandSpec {
    name: "preview_voucher",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::DisbursementsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One voucher, what it is charged to and its checks.
pub const GET_VOUCHER: CommandSpec = CommandSpec {
    name: "get_voucher",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Post a voucher with its check. It is final: there is no edit and no delete.
pub const POST_VOUCHER: CommandSpec = CommandSpec {
    name: "post_voucher",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::DisbursementsPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Cancel a posted voucher and its check.
pub const CANCEL_VOUCHER: CommandSpec = CommandSpec {
    name: "cancel_voucher",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::TransactionsCancel,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The check register (M6-07).
pub const LIST_CHECKS: CommandSpec = CommandSpec {
    name: "list_checks",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Replace a spoiled check. The old number stays used.
pub const REPLACE_CHECK: CommandSpec = CommandSpec {
    name: "replace_check",
    access: Access::Permitted {
        feature: Feature::DisbursementsMonitoring,
        permission: Permission::ChecksPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Search the suppliers directory (M6-02). Reading it is not activity.
pub const LIST_SUPPLIERS: CommandSpec = CommandSpec {
    name: "list_suppliers",
    access: Access::Permitted {
        feature: Feature::SuppliersDirectory,
        permission: Permission::SuppliersManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Add a supplier.
pub const CREATE_SUPPLIER: CommandSpec = CommandSpec {
    name: "create_supplier",
    access: Access::Permitted {
        feature: Feature::SuppliersDirectory,
        permission: Permission::SuppliersManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Edit a supplier. Vouchers already posted keep their own copy.
pub const UPDATE_SUPPLIER: CommandSpec = CommandSpec {
    name: "update_supplier",
    access: Access::Permitted {
        feature: Feature::SuppliersDirectory,
        permission: Permission::SuppliersManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Deactivate or reactivate a supplier. There is no delete.
pub const SET_SUPPLIER_ACTIVE: CommandSpec = CommandSpec {
    name: "set_supplier_active",
    access: Access::Permitted {
        feature: Feature::SuppliersDirectory,
        permission: Permission::SuppliersManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Every account, for the Users page (M1-13). Reading is not activity.
pub const LIST_USERS: CommandSpec = CommandSpec {
    name: "list_users",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::UsersManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Create an Administrator or Treasurer account with a temporary password.
pub const CREATE_USER: CommandSpec = CommandSpec {
    name: "create_user",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::UsersManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Give an account the Administrator or Treasurer role.
pub const CHANGE_USER_ROLE: CommandSpec = CommandSpec {
    name: "change_user_role",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::UsersManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Reset a non-Administrator's forgotten password to a temporary one.
pub const RESET_USER_PASSWORD: CommandSpec = CommandSpec {
    name: "reset_user_password",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::UsersManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Deactivate an account. There is no delete.
pub const DEACTIVATE_USER: CommandSpec = CommandSpec {
    name: "deactivate_user",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::UsersManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// One page of the audit log, read-only (M1-13). Reading is not activity.
pub const LIST_AUDIT_LOG: CommandSpec = CommandSpec {
    name: "list_audit_log",
    access: Access::Permitted {
        feature: Feature::LocalPasswordSecurity,
        permission: Permission::AuditView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// The app version and license note, for every signed-in user (M1-13).
pub const GET_ABOUT: CommandSpec = CommandSpec {
    name: "get_about",
    access: Access::SignedIn {
        feature: Feature::LicenseActivation,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Official receipt booklets and receipts (M2, decision 0015): the
/// Treasurer, under `collections.receipts`. Reads are not activity.
pub const LIST_OR_BOOKLETS: CommandSpec = CommandSpec {
    name: "list_or_booklets",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Register a booklet.
pub const CREATE_OR_BOOKLET: CommandSpec = CommandSpec {
    name: "create_or_booklet",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Edit a booklet that has no receipt yet. There is no delete.
pub const UPDATE_OR_BOOKLET: CommandSpec = CommandSpec {
    name: "update_or_booklet",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// What the receipt form offers.
pub const GET_RECEIPT_FORM: CommandSpec = CommandSpec {
    name: "get_receipt_form",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One page of receipts.
pub const LIST_RECEIPTS: CommandSpec = CommandSpec {
    name: "list_receipts",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Check a receipt and add it up, without saving it.
pub const PREVIEW_RECEIPT: CommandSpec = CommandSpec {
    name: "preview_receipt",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Record a receipt. It is final: there is no edit and no delete.
pub const POST_RECEIPT: CommandSpec = CommandSpec {
    name: "post_receipt",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Cancel a recorded receipt.
pub const CANCEL_RECEIPT: CommandSpec = CommandSpec {
    name: "cancel_receipt",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::TransactionsCancel,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Record a spoiled form nothing was collected with.
pub const CANCEL_UNUSED_RECEIPT: CommandSpec = CommandSpec {
    name: "cancel_unused_receipt",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::TransactionsCancel,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Replace a wrongly typed entry. The old one stays on record.
pub const CORRECT_RECEIPT: CommandSpec = CommandSpec {
    name: "correct_receipt",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::TransactionsCancel,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// What the next RCD would start from (M2-05, decision 0016).
pub const GET_RCD_FORM: CommandSpec = CommandSpec {
    name: "get_rcd_form",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One page of RCDs.
pub const LIST_RCDS: CommandSpec = CommandSpec {
    name: "list_rcds",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Work out an RCD, without saving it.
pub const PREVIEW_RCD: CommandSpec = CommandSpec {
    name: "preview_rcd",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One RCD exactly as posted.
pub const GET_RCD: CommandSpec = CommandSpec {
    name: "get_rcd",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Post an RCD. It is final: there is no edit and no delete.
pub const POST_RCD: CommandSpec = CommandSpec {
    name: "post_rcd",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::CollectionsPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Cancel the newest posted RCD.
pub const CANCEL_RCD: CommandSpec = CommandSpec {
    name: "cancel_rcd",
    access: Access::Permitted {
        feature: Feature::CollectionsReceipts,
        permission: Permission::TransactionsCancel,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The bank accounts (M3-01, decision 0017).
pub const LIST_BANK_ACCOUNTS: CommandSpec = CommandSpec {
    name: "list_bank_accounts",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::BankReconcile,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Add a bank account.
pub const CREATE_BANK_ACCOUNT: CommandSpec = CommandSpec {
    name: "create_bank_account",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::BankReconcile,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Edit a bank account. A used one's bank and number are fixed.
pub const UPDATE_BANK_ACCOUNT: CommandSpec = CommandSpec {
    name: "update_bank_account",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::BankReconcile,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Deactivate or reactivate a bank account. There is no delete.
pub const SET_BANK_ACCOUNT_ACTIVE: CommandSpec = CommandSpec {
    name: "set_bank_account_active",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::BankReconcile,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The opening balances and what the form offers (M3-02).
pub const GET_OPENING_BALANCES: CommandSpec = CommandSpec {
    name: "get_opening_balances",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::FiscalYearsManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Check opening balances, without saving them.
pub const PREVIEW_OPENING_BALANCES: CommandSpec = CommandSpec {
    name: "preview_opening_balances",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::FiscalYearsManage,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Save or correct the opening balances.
pub const SAVE_OPENING_BALANCES: CommandSpec = CommandSpec {
    name: "save_opening_balances",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::FiscalYearsManage,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// What is undeposited and where it can go (M3-03).
pub const GET_DEPOSIT_FORM: CommandSpec = CommandSpec {
    name: "get_deposit_form",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One page of deposits.
pub const LIST_DEPOSITS: CommandSpec = CommandSpec {
    name: "list_deposits",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Check a deposit and work out its amount, without saving it.
pub const PREVIEW_DEPOSIT: CommandSpec = CommandSpec {
    name: "preview_deposit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One deposit and what it covers.
pub const GET_DEPOSIT: CommandSpec = CommandSpec {
    name: "get_deposit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Post a deposit. It is final: there is no edit and no delete.
pub const POST_DEPOSIT: CommandSpec = CommandSpec {
    name: "post_deposit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Cancel a posted deposit.
pub const CANCEL_DEPOSIT: CommandSpec = CommandSpec {
    name: "cancel_deposit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::TransactionsCancel,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The accounts and funds the bank credit form offers.
pub const GET_BANK_CREDIT_FORM: CommandSpec = CommandSpec {
    name: "get_bank_credit_form",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One page of bank credits.
pub const LIST_BANK_CREDITS: CommandSpec = CommandSpec {
    name: "list_bank_credits",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Check a bank credit and add it up, without saving it.
pub const PREVIEW_BANK_CREDIT: CommandSpec = CommandSpec {
    name: "preview_bank_credit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One bank credit and what it is for.
pub const GET_BANK_CREDIT: CommandSpec = CommandSpec {
    name: "get_bank_credit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Post a bank credit. It is final: there is no edit and no delete.
pub const POST_BANK_CREDIT: CommandSpec = CommandSpec {
    name: "post_bank_credit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::DepositsPost,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Cancel a posted bank credit.
pub const CANCEL_BANK_CREDIT: CommandSpec = CommandSpec {
    name: "cancel_bank_credit",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::TransactionsCancel,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The months and bank accounts that have a cashbook.
pub const GET_CASHBOOK_FORM: CommandSpec = CommandSpec {
    name: "get_cashbook_form",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// One month of cash in treasury or of a bank account, computed from
/// posted records.
pub const GET_CASHBOOK: CommandSpec = CommandSpec {
    name: "get_cashbook",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// The months, and which are closed.
pub const LIST_MONTHS: CommandSpec = CommandSpec {
    name: "list_months",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::ReportsView,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// What closing a month would save. Saves nothing.
pub const PREVIEW_CLOSE_MONTH: CommandSpec = CommandSpec {
    name: "preview_close_month",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::PeriodsClose,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Closes the next month (Treasurer).
pub const CLOSE_MONTH: CommandSpec = CommandSpec {
    name: "close_month",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::PeriodsClose,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Reopens the newest closed month, with a reason (Administrator).
pub const REOPEN_MONTH: CommandSpec = CommandSpec {
    name: "reopen_month",
    access: Access::Permitted {
        feature: Feature::CashbookComputation,
        permission: Permission::PeriodsReopen,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The last backup's date and the chosen folder.
pub const GET_BACKUP_INFO: CommandSpec = CommandSpec {
    name: "get_backup_info",
    access: Access::Permitted {
        feature: Feature::BackupRestore,
        permission: Permission::BackupCreate,
    },
    counts_as_activity: false,
    allowed_before_password_change: false,
};

/// Opens the folder window and keeps the folder picked for backups.
pub const CHOOSE_BACKUP_FOLDER: CommandSpec = CommandSpec {
    name: "choose_backup_folder",
    access: Access::Permitted {
        feature: Feature::BackupRestore,
        permission: Permission::BackupCreate,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Saves an encrypted backup in the chosen folder.
pub const CREATE_BACKUP: CommandSpec = CommandSpec {
    name: "create_backup",
    access: Access::Permitted {
        feature: Feature::BackupRestore,
        permission: Permission::BackupCreate,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Opens the file window and keeps the backup file picked (M4-05).
pub const CHOOSE_RESTORE_FILE: CommandSpec = CommandSpec {
    name: "choose_restore_file",
    access: Access::Permitted {
        feature: Feature::BackupRestore,
        permission: Permission::BackupRestore,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Checks the picked backup and its password, and says what it holds.
pub const CHECK_RESTORE_FILE: CommandSpec = CommandSpec {
    name: "check_restore_file",
    access: Access::Permitted {
        feature: Feature::BackupRestore,
        permission: Permission::BackupRestore,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// Replaces the records with the checked backup, after the user confirms.
pub const RESTORE_BACKUP: CommandSpec = CommandSpec {
    name: "restore_backup",
    access: Access::Permitted {
        feature: Feature::BackupRestore,
        permission: Permission::BackupRestore,
    },
    counts_as_activity: true,
    allowed_before_password_change: false,
};

/// The same as [`CHOOSE_RESTORE_FILE`] without a login (M4-06, decision 0019,
/// rule 18): refused unless no Administrator exists yet, or the database is
/// missing or cannot be unlocked.
pub const CHOOSE_RECOVERY_FILE: CommandSpec = CommandSpec {
    name: "choose_recovery_file",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// The same as [`CHECK_RESTORE_FILE`], in the cases of [`CHOOSE_RECOVERY_FILE`].
pub const CHECK_RECOVERY_FILE: CommandSpec = CommandSpec {
    name: "check_recovery_file",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// The same as [`RESTORE_BACKUP`], in the cases of [`CHOOSE_RECOVERY_FILE`].
pub const RESTORE_RECOVERY_FILE: CommandSpec = CommandSpec {
    name: "restore_recovery_file",
    access: Access::Public,
    counts_as_activity: false,
    allowed_before_password_change: true,
};

/// Every command, in the order the shell registers them.
pub const COMMANDS: &[CommandSpec] = &[
    GET_DATABASE_STATUS,
    LOGIN,
    RESET_PASSWORD_WITH_RECOVERY_CODE,
    COMPLETE_FIRST_RUN_SETUP,
    GET_SESSION,
    LOGOUT,
    LOCK,
    CHANGE_PASSWORD,
    RECORD_ACTIVITY,
    GET_DASHBOARD,
    SET_FEATURE_ENABLED,
    GET_SETTINGS,
    SAVE_BARANGAY_PROFILE,
    SAVE_SIGNATORIES,
    SAVE_NUMBERING,
    SAVE_DISPLAY,
    GET_SECURITY_SETTINGS,
    SAVE_SECURITY_SETTINGS,
    LIST_FISCAL_YEARS,
    CREATE_FISCAL_YEAR,
    LIST_FUNDS,
    CREATE_FUND,
    UPDATE_FUND,
    SET_FUND_ACTIVE,
    LOAD_FUND_TEMPLATE,
    LIST_ACCOUNTS,
    CREATE_ACCOUNT,
    UPDATE_ACCOUNT,
    SET_ACCOUNT_ACTIVE,
    LOAD_ACCOUNT_SEED,
    LIST_OR_BOOKLETS,
    CREATE_OR_BOOKLET,
    UPDATE_OR_BOOKLET,
    GET_RECEIPT_FORM,
    LIST_RECEIPTS,
    PREVIEW_RECEIPT,
    POST_RECEIPT,
    CANCEL_RECEIPT,
    CANCEL_UNUSED_RECEIPT,
    CORRECT_RECEIPT,
    GET_RCD_FORM,
    LIST_RCDS,
    PREVIEW_RCD,
    GET_RCD,
    POST_RCD,
    CANCEL_RCD,
    LIST_BANK_ACCOUNTS,
    CREATE_BANK_ACCOUNT,
    UPDATE_BANK_ACCOUNT,
    SET_BANK_ACCOUNT_ACTIVE,
    GET_OPENING_BALANCES,
    PREVIEW_OPENING_BALANCES,
    SAVE_OPENING_BALANCES,
    GET_DEPOSIT_FORM,
    LIST_DEPOSITS,
    PREVIEW_DEPOSIT,
    GET_DEPOSIT,
    POST_DEPOSIT,
    CANCEL_DEPOSIT,
    GET_BANK_CREDIT_FORM,
    LIST_BANK_CREDITS,
    PREVIEW_BANK_CREDIT,
    GET_BANK_CREDIT,
    POST_BANK_CREDIT,
    CANCEL_BANK_CREDIT,
    GET_CASHBOOK_FORM,
    GET_CASHBOOK,
    LIST_MONTHS,
    PREVIEW_CLOSE_MONTH,
    CLOSE_MONTH,
    REOPEN_MONTH,
    GET_BUDGET_FORM,
    GET_BUDGET,
    GET_SAOB,
    GET_BUDGET_ENTRY,
    START_ANNUAL_BUDGET,
    START_SUPPLEMENTAL_BUDGET,
    SET_BUDGET_ITEM_CONTINUING,
    COPY_CANCELLED_BUDGET,
    SAVE_BUDGET_ORDINANCE,
    SAVE_BUDGET_ITEM,
    REMOVE_BUDGET_ITEM,
    DISCARD_BUDGET_DRAFT,
    PREVIEW_BUDGET,
    POST_BUDGET,
    CANCEL_BUDGET,
    LIST_SUPPLIERS,
    CREATE_SUPPLIER,
    UPDATE_SUPPLIER,
    SET_SUPPLIER_ACTIVE,
    GET_VOUCHER_FORM,
    LIST_VOUCHERS,
    PREVIEW_VOUCHER,
    GET_VOUCHER,
    POST_VOUCHER,
    CANCEL_VOUCHER,
    LIST_CHECKS,
    REPLACE_CHECK,
    LIST_USERS,
    CREATE_USER,
    CHANGE_USER_ROLE,
    RESET_USER_PASSWORD,
    DEACTIVATE_USER,
    LIST_AUDIT_LOG,
    GET_BACKUP_INFO,
    CHOOSE_BACKUP_FOLDER,
    CREATE_BACKUP,
    CHOOSE_RESTORE_FILE,
    CHECK_RESTORE_FILE,
    RESTORE_BACKUP,
    CHOOSE_RECOVERY_FILE,
    CHECK_RECOVERY_FILE,
    RESTORE_RECOVERY_FILE,
    GET_ABOUT,
];
