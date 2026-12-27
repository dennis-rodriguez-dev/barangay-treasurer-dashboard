//! Request, response and error types of the app's commands (M1-08). They
//! are what the UI sends and receives; the TypeScript copies in
//! `src/lib/api/generated/commands.ts` are generated from them by a test,
//! so the two cannot drift apart.
//!
//! No response holds a password hash, a session token or a key. The only
//! secrets ever returned are a new recovery code, which the Administrator
//! must print (decision 0006, rule 5), and a new temporary password after
//! the Administrator creates an account or resets its password (M1-13),
//! shown once to hand over.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use zeroize::Zeroizing;

use crate::error::StorageError;

/// A password or recovery code typed by the user. Wiped from memory when
/// dropped, never shown by `Debug`, and never sent back to the UI (it has
/// no `Serialize`).
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// Wraps typed text.
    pub fn new(text: impl Into<String>) -> Self {
        Self(Zeroizing::new(text.into()))
    }

    /// The text.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([redacted])")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Secret::new)
    }
}

/// `login`: username and password.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LoginRequest {
    /// The username (not case-sensitive).
    pub username: String,
    /// The password.
    #[cfg_attr(test, ts(type = "string"))]
    pub password: Secret,
}

/// `change_password`: the current and the new password.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChangePasswordRequest {
    /// The current password.
    #[cfg_attr(test, ts(type = "string"))]
    pub current_password: Secret,
    /// The new password.
    #[cfg_attr(test, ts(type = "string"))]
    pub new_password: Secret,
}

/// `reset_password_with_recovery_code`: an Administrator who forgot the
/// password sets a new one with the printed recovery code.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RecoveryResetRequest {
    /// The Administrator's username.
    pub username: String,
    /// The printed recovery code.
    #[cfg_attr(test, ts(type = "string"))]
    pub recovery_code: Secret,
    /// The new password.
    #[cfg_attr(test, ts(type = "string"))]
    pub new_password: Secret,
}

/// The result of a recovery reset: the new recovery code, shown once to
/// print, because the old one is used up. It does not log in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RecoveryResetResponse {
    /// The new code as printed, `XXXXX-XXXXX-XXXXX-XXXXX`.
    pub new_recovery_code: String,
}

impl fmt::Debug for RecoveryResetResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryResetResponse { new_recovery_code: [redacted] }")
    }
}

/// `complete_first_run_setup`: the barangay profile and the first
/// Administrator, collected by the setup wizard (M1-14).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CompleteSetupRequest {
    /// The barangay's name (required).
    pub barangay_name: String,
    /// City or municipality (required).
    pub municipality: String,
    /// Province (required).
    pub province: String,
    /// Region (required, free text).
    pub region: String,
    /// Address (optional).
    pub address: String,
    /// Telephone, mobile or email (optional).
    pub contact: String,
    /// The Administrator's login name.
    pub username: String,
    /// The Administrator's full name.
    pub full_name: String,
    /// The Administrator's password, chosen by them.
    #[cfg_attr(test, ts(type = "string"))]
    pub password: Secret,
}

/// The result of first-run setup: the Administrator's session, and the
/// recovery code shown once to print (decision 0006, rule 5).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetupResponse {
    /// The signed-in Administrator.
    pub session: SessionInfo,
    /// The recovery code as printed, `XXXXX-XXXXX-XXXXX-XXXXX`.
    pub recovery_code: String,
}

impl fmt::Debug for SetupResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetupResponse")
            .field("session", &self.session)
            .field("recovery_code", &"[redacted]")
            .finish()
    }
}

/// `set_feature_enabled`: turn an optional feature on or off.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetFeatureEnabledRequest {
    /// The feature key, `module.feature`.
    pub feature_key: String,
    /// `true` to turn it on.
    pub enabled: bool,
}

/// `save_barangay_profile`: the barangay's name and location (M1-10).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaveBarangayProfileRequest {
    /// The barangay's name (required).
    pub barangay_name: String,
    /// City or municipality (required).
    pub municipality: String,
    /// Province (required).
    pub province: String,
    /// Region (required, free text).
    pub region: String,
    /// Address (optional).
    pub address: String,
    /// Telephone, mobile or email (optional).
    pub contact: String,
}

/// `save_signatories`: the two signatories (M1-10).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaveSignatoriesRequest {
    /// The Punong Barangay's full name.
    pub punong_barangay_name: String,
    /// The Barangay Treasurer's full name.
    pub treasurer_name: String,
}

/// `save_numbering`: the provisional RCD and DV number patterns (M1-10).
/// Values are sent as typed; Rust checks them.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaveNumberingRequest {
    /// Pattern of report of collections and deposits numbers.
    pub rcd_pattern: String,
    /// Digits in the RCD serial, 3 to 6.
    pub rcd_serial_digits: String,
    /// Pattern of disbursement voucher numbers.
    pub dv_pattern: String,
    /// Digits in the DV serial, 3 to 6.
    pub dv_serial_digits: String,
}

/// `save_display`: the text size (M1-10).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaveDisplayRequest {
    /// `normal` or `larger`.
    pub text_size: String,
}

/// `save_security_settings`: the auto-lock time (M1-10). Sent as typed.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaveSecuritySettingsRequest {
    /// Minutes of inactivity before the auto-lock, 1 to 60.
    pub auto_lock_minutes: String,
}

/// `create_fiscal_year`: the year to create (M1-10).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateFiscalYearRequest {
    /// The year, for example 2027.
    pub year: i32,
}

/// The barangay profile as stored (M1-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BarangayProfileInfo {
    /// The barangay's name.
    pub barangay_name: String,
    /// City or municipality.
    pub municipality: String,
    /// Province.
    pub province: String,
    /// Region.
    pub region: String,
    /// Address.
    pub address: String,
    /// Telephone, mobile or email.
    pub contact: String,
}

/// The two signatories (M1-10). Empty until saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SignatoriesInfo {
    /// The Punong Barangay's full name.
    pub punong_barangay_name: String,
    /// The Barangay Treasurer's full name.
    pub treasurer_name: String,
}

/// One provisional document number pattern, with an example from Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct NumberPatternInfo {
    /// The pattern, for example `{YYYY}-{MM}-{SERIAL}`.
    pub pattern: String,
    /// Digits in the serial.
    pub serial_digits: u32,
    /// An example number, for example `2027-03-0045`.
    pub preview: String,
}

/// Everything on the Barangay profile, Signatories, Numbering and Display
/// tabs (M1-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SettingsInfo {
    /// The profile, or `null` until it is first saved.
    pub profile: Option<BarangayProfileInfo>,
    /// The signatories.
    pub signatories: SignatoriesInfo,
    /// Report of collections and deposits numbers (provisional).
    pub rcd_numbering: NumberPatternInfo,
    /// Disbursement voucher numbers (provisional).
    pub dv_numbering: NumberPatternInfo,
    /// `normal` or `larger`.
    pub text_size: String,
}

/// The Security tab (M1-10): the editable auto-lock time and the fixed
/// lockout rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SecuritySettingsInfo {
    /// Minutes of inactivity before the auto-lock.
    pub auto_lock_minutes: u32,
    /// The shortest auto-lock time accepted.
    pub min_auto_lock_minutes: u32,
    /// The longest auto-lock time accepted.
    pub max_auto_lock_minutes: u32,
    /// Failed attempts that lock an account (a fixed rule).
    pub lockout_attempts: u32,
    /// Minutes an account stays locked (a fixed rule).
    pub lockout_minutes: u32,
}

/// One accounting period (M1-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PeriodInfo {
    /// The month, 1 to 12.
    pub month: u32,
    /// The period's name, for example `January 2027`.
    pub label: String,
    /// First day, `YYYY-MM-DD`.
    pub start_date: String,
    /// Last day, `YYYY-MM-DD`.
    pub end_date: String,
    /// `Open` or `Closed`.
    pub status: String,
}

/// One fiscal year with its periods (M1-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FiscalYearInfo {
    /// The year, for example 2027.
    pub year: i32,
    /// First day, `YYYY-MM-DD`.
    pub start_date: String,
    /// Last day, `YYYY-MM-DD`.
    pub end_date: String,
    /// `Open` or `Closed`.
    pub status: String,
    /// The 12 periods, January first.
    pub periods: Vec<PeriodInfo>,
}

/// The Fiscal years page (M1-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FiscalYearsInfo {
    /// Every fiscal year, newest first.
    pub years: Vec<FiscalYearInfo>,
    /// The earliest year that can be created.
    pub first_year: i32,
    /// The latest year that can be created (next year, Philippine time).
    pub last_year: i32,
}

/// `create_fund`: a new fund as typed (M1-11).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateFundRequest {
    /// The code, for example `DF`.
    pub code: String,
    /// The name.
    pub name: String,
    /// The set-aside percentage as typed, for example `20` or `12.5`.
    pub set_aside: String,
}

/// `update_fund`: the fund's id and its fields as typed (M1-11).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpdateFundRequest {
    /// The fund's id.
    pub id: i64,
    /// The code. It can change only while the fund is unused.
    pub code: String,
    /// The name.
    pub name: String,
    /// The set-aside percentage as typed.
    pub set_aside: String,
}

/// `set_fund_active` and `set_account_active`: deactivate or reactivate
/// a record. There is no delete.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetActiveRequest {
    /// The record's id.
    pub id: i64,
    /// `false` to deactivate, `true` to reactivate.
    pub active: bool,
}

/// One fund, formatted by Rust (M1-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FundInfo {
    /// The fund's id.
    pub id: i64,
    /// The code.
    pub code: String,
    /// The name.
    pub name: String,
    /// The set-aside percentage, for example `20.00%`. Never enforced.
    pub set_aside: String,
    /// The percentage as the form shows it, for example `20.00`.
    pub set_aside_input: String,
    /// What the percentage is taken from, for template funds (text only).
    pub calculation_base: String,
    /// The kind of rule in the manual, for template funds (text only).
    pub kind: String,
    /// The legal reference, for template funds (text only).
    pub legal_reference: String,
    /// `false` once deactivated.
    pub active: bool,
    /// `Active` or `Inactive`.
    pub status: String,
    /// `true` if other records refer to it, so its code is fixed.
    pub used: bool,
}

/// The Funds page (M1-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FundsInfo {
    /// Every fund, in menu order.
    pub funds: Vec<FundInfo>,
    /// How many standard template funds are not there yet.
    pub template_missing: u32,
}

/// `load_fund_template`: how many funds were added, and the updated list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FundTemplateResult {
    /// Funds added (0 if every template code already exists).
    pub added: u32,
    /// The updated list.
    pub funds: FundsInfo,
}

/// `list_accounts`: what to search for (M1-12).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListAccountsRequest {
    /// Part of a code or title; empty lists every account.
    pub query: String,
}

/// `create_account`: a new account as typed (M1-12).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateAccountRequest {
    /// The code, for example `5-02-030`.
    pub code: String,
    /// The title.
    pub title: String,
    /// `income` or `expense`.
    pub account_class: String,
}

/// `update_account`: the account's id and its fields as typed (M1-12).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpdateAccountRequest {
    /// The account's id.
    pub id: i64,
    /// The code. It can change only while the account is unused.
    pub code: String,
    /// The title.
    pub title: String,
    /// `income` or `expense`. It can change only while the account is unused.
    pub account_class: String,
}

/// One account class the form offers (M1-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AccountClassOption {
    /// `income` or `expense`.
    pub key: String,
    /// `Income` or `Expense`.
    pub label: String,
}

/// One account, formatted by Rust (M1-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AccountInfo {
    /// The account's id.
    pub id: i64,
    /// The code.
    pub code: String,
    /// The title.
    pub title: String,
    /// `income` or `expense`.
    pub account_class: String,
    /// `Income` or `Expense`.
    pub class_label: String,
    /// `false` once deactivated.
    pub active: bool,
    /// `Active` or `Inactive`.
    pub status: String,
    /// `true` if other records refer to it, so its code and class are fixed.
    pub used: bool,
}

/// The Chart of accounts page (M1-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AccountsInfo {
    /// The accounts that match the search, ordered by code.
    pub accounts: Vec<AccountInfo>,
    /// How many accounts exist in all.
    pub total: u32,
    /// How many accounts of the bundled standard list are not there yet.
    pub seed_missing: u32,
    /// The classes the form offers.
    pub classes: Vec<AccountClassOption>,
}

/// `load_account_seed`: how many accounts were added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AccountSeedResult {
    /// Accounts added (0 if every code of the list already exists).
    pub added: u32,
}

/// `create_user`: a new account (M1-13). The app makes its temporary
/// password, so the Administrator never types one.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateUserRequest {
    /// The login name.
    pub username: String,
    /// The person's full name.
    pub full_name: String,
    /// The role key: `administrator` or `treasurer`.
    pub role: String,
}

/// `change_user_role`: give an account another role (M1-13).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChangeUserRoleRequest {
    /// The account's id.
    pub id: i64,
    /// The role key: `administrator` or `treasurer`.
    pub role: String,
}

/// `reset_user_password` and `deactivate_user`: the account (M1-13).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UserIdRequest {
    /// The account's id.
    pub id: i64,
}

/// A role an account can be given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RoleOption {
    /// The key, for example `treasurer`.
    pub key: String,
    /// The name, for example `Treasurer`.
    pub name: String,
}

/// One account on the Users page (M1-13), with what the Administrator may
/// do to it, decided by Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UserInfo {
    /// The id.
    pub id: i64,
    /// The username.
    pub username: String,
    /// The full name.
    pub full_name: String,
    /// The role key.
    pub role: String,
    /// The role's name.
    pub role_name: String,
    /// `Active`, `Must change password` or `Deactivated`.
    pub status: String,
    /// `true` for the signed-in Administrator's own account.
    pub is_you: bool,
    /// `true` if the Administrator may reset this account's password.
    pub can_reset_password: bool,
    /// `true` if the Administrator may change this account's role.
    pub can_change_role: bool,
    /// `true` if the Administrator may deactivate this account.
    pub can_deactivate: bool,
}

/// The Users page (M1-13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UsersInfo {
    /// Every account, active ones first.
    pub users: Vec<UserInfo>,
    /// The roles an account can be given: Administrator and Treasurer.
    pub roles: Vec<RoleOption>,
}

/// The result of `create_user`, `change_user_role` or
/// `reset_user_password`: the updated list and the one-time secrets to hand
/// over. The temporary password and recovery code are shown once and never
/// stored in readable form.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UserChangeResult {
    /// The updated list.
    pub users: UsersInfo,
    /// The account's username.
    pub username: String,
    /// A new temporary password, after creating an account or resetting
    /// its password.
    pub temporary_password: Option<String>,
    /// A new recovery code to print, `XXXXX-XXXXX-XXXXX-XXXXX`, when the
    /// account is or becomes an Administrator.
    pub recovery_code: Option<String>,
}

impl fmt::Debug for UserChangeResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserChangeResult")
            .field("users", &self.users)
            .field("username", &self.username)
            .field("temporary_password", &"[redacted]")
            .field("recovery_code", &"[redacted]")
            .finish()
    }
}

/// `create_or_booklet`: a booklet as typed (M2-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateBookletRequest {
    /// The series letters, or empty.
    pub series: String,
    /// The first number, as printed.
    pub first: String,
    /// The last number, as printed.
    pub last: String,
    /// The next unused number, or empty for a new booklet.
    pub next: String,
    /// The date received, `YYYY-MM-DD`.
    pub received_on: String,
}

/// `update_or_booklet`: the booklet's id and its details as typed. Only
/// before its first receipt (M2-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpdateBookletRequest {
    /// The booklet's id.
    pub id: i64,
    /// The series letters, or empty.
    pub series: String,
    /// The first number, as printed.
    pub first: String,
    /// The last number, as printed.
    pub last: String,
    /// The next unused number, or empty for a new booklet.
    pub next: String,
    /// The date received, `YYYY-MM-DD`.
    pub received_on: String,
}

/// One booklet, formatted by Rust (M2-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BookletInfo {
    /// The booklet's id.
    pub id: i64,
    /// The whole range, for example `0000051 to 0000100`.
    pub range: String,
    /// The next number, or empty once the last is used.
    pub next_number: String,
    /// Skipped numbers with no record yet, or empty.
    pub missing: String,
    /// How many numbers have no record yet.
    pub remaining: String,
    /// The date received, `YYYY-MM-DD`.
    pub received_on: String,
    /// `true` once a receipt was recorded or a posted RCD lists it, so the
    /// booklet is fixed.
    pub used: bool,
    /// `Unused`, `In use` or `Finished`.
    pub status: String,
    /// The series letters, for the form.
    pub series: String,
    /// The first number, for the form.
    pub first: String,
    /// The last number, for the form.
    pub last: String,
    /// The first number the app records, for the form.
    pub start: String,
}

/// The OR booklets tab (M2-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BookletsInfo {
    /// Every booklet, oldest first.
    pub booklets: Vec<BookletInfo>,
    /// Today's Philippine date, `YYYY-MM-DD`, for a new booklet.
    pub today: String,
}

/// A choice in the receipt form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptOption {
    /// The id to send back.
    pub id: i64,
    /// The text to show.
    pub label: String,
}

/// A booklet in the receipt form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptBookletOption {
    /// The booklet's id.
    pub id: i64,
    /// The range, and the skipped numbers if any.
    pub label: String,
    /// The number to offer, digits only, or empty.
    pub next: String,
}

/// `get_receipt_form`: what the receipt form offers (M2-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptFormInfo {
    /// Today's Philippine date, `YYYY-MM-DD`.
    pub today: String,
    /// Booklets with numbers left, those in use first.
    pub booklets: Vec<ReceiptBookletOption>,
    /// Active income accounts.
    pub accounts: Vec<ReceiptOption>,
    /// Active funds, in menu order.
    pub funds: Vec<ReceiptOption>,
    /// The General Fund, or the first active fund.
    pub default_fund_id: Option<i64>,
    /// Most lines on one receipt.
    pub max_lines: u32,
    /// What to set up first, or empty when receipts can be recorded.
    pub not_ready: String,
}

/// One line of a receipt as typed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptLineRequest {
    /// The income account's id.
    pub account_id: i64,
    /// The fund's id.
    pub fund_id: i64,
    /// The amount as typed.
    pub amount: String,
}

/// A receipt as typed in the form (M2-03).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptRequest {
    /// The booklet's id.
    pub booklet_id: i64,
    /// The number, digits only.
    pub number: String,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// Who paid.
    pub payor: String,
    /// `cash` or `check`.
    pub payment_mode: String,
    /// The check's bank; ignored for cash.
    pub check_bank: String,
    /// The check's number; ignored for cash.
    pub check_number: String,
    /// The check's date; ignored for cash.
    pub check_date: String,
    /// What was collected, 1 to 10 lines.
    pub lines: Vec<ReceiptLineRequest>,
}

/// `preview_receipt`: check a receipt without saving it (M2-03).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PreviewReceiptRequest {
    /// The receipt.
    pub receipt: ReceiptRequest,
    /// The entry it would correct, if any.
    pub replaces: Option<i64>,
}

/// One line of a receipt preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptPreviewLine {
    /// The account and fund.
    pub label: String,
    /// The amount.
    pub amount: String,
}

/// What would be posted, formatted by Rust (M2-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptPreviewInfo {
    /// The number as printed.
    pub number: String,
    /// The date in words.
    pub date: String,
    /// Who paid.
    pub payor: String,
    /// How it was paid.
    pub payment: String,
    /// Each line.
    pub lines: Vec<ReceiptPreviewLine>,
    /// The total.
    pub total: String,
    /// Numbers it would skip, or empty.
    pub skipped: String,
}

/// `post_receipt`: record a receipt (M2-03).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PostReceiptRequest {
    /// The receipt.
    pub receipt: ReceiptRequest,
    /// Confirms the skipped numbers shown in the preview.
    pub allow_skipped: bool,
}

/// `cancel_receipt`: cancel a recorded receipt (M2-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CancelReceiptRequest {
    /// The receipt's id.
    pub id: i64,
    /// Why.
    pub reason: String,
}

/// `cancel_unused_receipt`: record a spoiled form nothing was collected
/// with (M2-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CancelUnusedReceiptRequest {
    /// The booklet's id.
    pub booklet_id: i64,
    /// The number, digits only.
    pub number: String,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// Why.
    pub reason: String,
    /// Confirms that numbers it skips will be recorded later.
    pub allow_skipped: bool,
}

/// `correct_receipt`: replace a wrongly typed entry (M2-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CorrectReceiptRequest {
    /// The wrong entry's id.
    pub id: i64,
    /// The receipt as it should be.
    pub receipt: ReceiptRequest,
    /// Why.
    pub reason: String,
    /// Confirms the skipped numbers shown in the preview.
    pub allow_skipped: bool,
}

/// `list_receipts`: what to list (M2-03).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListReceiptsRequest {
    /// Part of a number or payor, or empty.
    pub query: String,
    /// The first date, `YYYY-MM-DD`, or empty.
    pub from: String,
    /// The last date, `YYYY-MM-DD`, or empty.
    pub to: String,
    /// The page, from 1.
    pub page: u32,
}

/// One line of a receipt, formatted by Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptLineInfo {
    /// The account, code and title.
    pub account: String,
    /// The fund code.
    pub fund: String,
    /// The amount.
    pub amount: String,
}

/// One receipt entry, formatted by Rust (M2-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptInfo {
    /// The entry's id.
    pub id: i64,
    /// The number as printed.
    pub number: String,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// Who paid, or empty.
    pub payor: String,
    /// How it was paid, or empty.
    pub payment: String,
    /// What it counts for: zero once cancelled or replaced.
    pub total: String,
    /// `Posted`, `Cancelled` or `Replaced`.
    pub status: String,
    /// Why it was cancelled or replaced, or empty.
    pub reason: String,
    /// The posted RCD that reports it, or empty.
    pub rcd: String,
    /// `true` while it is in effect and not in a posted RCD, so it can be
    /// cancelled or corrected.
    pub can_change: bool,
    /// What was collected, as recorded.
    pub lines: Vec<ReceiptLineInfo>,
    /// The entry as the form would send it, for a correction.
    pub form: ReceiptRequest,
}

/// A page of receipts (M2-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReceiptsInfo {
    /// The entries, newest date first.
    pub receipts: Vec<ReceiptInfo>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the filtered list.
    pub pages: u32,
    /// Entries in the filtered list.
    pub total: u32,
}

/// `preview_rcd` and `post_rcd`: the only choice in an RCD (M2-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdRequest {
    /// Report every unreported receipt up to this date, `YYYY-MM-DD`.
    pub to: String,
}

/// `list_rcds`: a page (M2-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListRcdsRequest {
    /// The page, from 1.
    pub page: u32,
}

/// `get_rcd`: which RCD (M2-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdIdRequest {
    /// The RCD's id.
    pub id: i64,
}

/// `cancel_rcd`: cancel the newest posted RCD (M2-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CancelRcdRequest {
    /// The RCD's id.
    pub id: i64,
    /// Why.
    pub reason: String,
}

/// What the next RCD would start from (M2-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdFormInfo {
    /// What is waiting, for example `12 unreported receipts, the oldest
    /// from March 2, 2027.`
    pub waiting: String,
    /// `true` if there is a receipt to report.
    pub ready: bool,
    /// The earliest "up to" date, `YYYY-MM-DD`, or empty.
    pub earliest: String,
    /// The latest "up to" date, `YYYY-MM-DD`, or empty.
    pub latest: String,
}

/// One RCD in the list, formatted by Rust (M2-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdInfo {
    /// The RCD's id.
    pub id: i64,
    /// The number.
    pub number: String,
    /// The first date, `YYYY-MM-DD`.
    pub from: String,
    /// The last date, `YYYY-MM-DD`.
    pub to: String,
    /// How many receipts it holds.
    pub receipts: String,
    /// What was collected.
    pub total: String,
    /// `Posted` or `Cancelled`.
    pub status: String,
    /// Why it was cancelled, or empty.
    pub reason: String,
    /// `true` for the newest posted RCD, the only one that can be
    /// cancelled.
    pub can_cancel: bool,
}

/// A page of RCDs (M2-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdsInfo {
    /// The RCDs, newest first.
    pub rcds: Vec<RcdInfo>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list.
    pub pages: u32,
    /// RCDs in the list.
    pub total: u32,
}

/// One receipt in an RCD, formatted by Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdReceiptInfo {
    /// The receipt entry's id.
    pub id: i64,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The number as printed.
    pub number: String,
    /// Who paid, or empty.
    pub payor: String,
    /// What was collected, or `Cancelled`.
    pub nature: String,
    /// How it was paid, or empty.
    pub payment: String,
    /// What it counts for.
    pub amount: String,
}

/// A total of one fund or account in an RCD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdTotalInfo {
    /// The code.
    pub code: String,
    /// The name or title.
    pub name: String,
    /// The amount.
    pub amount: String,
}

/// A quantity of receipts and their numbers, both empty for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdQuantityInfo {
    /// How many.
    pub quantity: String,
    /// Which numbers, as printed.
    pub numbers: String,
}

/// One booklet's accountability in an RCD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdBookletInfo {
    /// The booklet's id.
    pub id: i64,
    /// On hand before the RCD.
    pub beginning: RcdQuantityInfo,
    /// Received in it.
    pub received: RcdQuantityInfo,
    /// Issued in it, cancelled receipts included.
    pub issued: RcdQuantityInfo,
    /// Left at the end.
    pub ending: RcdQuantityInfo,
}

/// Everything an RCD shows, formatted by Rust (M2-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdReportInfo {
    /// The dates it covers, for example `March 2, 2027 to March 5, 2027`.
    pub period: String,
    /// The barangay's name.
    pub barangay_name: String,
    /// City or municipality.
    pub municipality: String,
    /// Province.
    pub province: String,
    /// The Treasurer who certifies it.
    pub treasurer_name: String,
    /// The receipts, by date and number.
    pub receipts: Vec<RcdReceiptInfo>,
    /// Collected in cash.
    pub cash: String,
    /// Collected by check.
    pub check: String,
    /// Everything collected.
    pub total: String,
    /// By fund.
    pub funds: Vec<RcdTotalInfo>,
    /// By income account.
    pub accounts: Vec<RcdTotalInfo>,
    /// Accountability for official receipts.
    pub booklets: Vec<RcdBookletInfo>,
}

/// `preview_rcd`: what would be posted. Nothing is saved (M2-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdPreviewInfo {
    /// The RCD.
    pub report: RcdReportInfo,
    /// What to put right before it can be posted. Empty when it can.
    pub blocked: Vec<String>,
}

/// `get_rcd` and `post_rcd`: one RCD exactly as posted, with its deposits
/// (M2-05, M3-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdDetailInfo {
    /// Its number and status.
    pub rcd: RcdInfo,
    /// What it reports.
    pub report: RcdReportInfo,
    /// The posted deposits of it recorded so far, oldest first (M3-04).
    pub deposits: Vec<RcdDepositInfo>,
    /// Today in the Philippines, for the printout, for example
    /// `March 5, 2027`. The deposits are the ones recorded by then.
    pub printed_on: String,
}

/// `create_bank_account` (M3-01).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateBankAccountRequest {
    /// The bank.
    pub bank_name: String,
    /// The branch, or empty.
    pub branch: String,
    /// The name on the account.
    pub account_name: String,
    /// The account number.
    pub account_number: String,
}

/// `update_bank_account` (M3-01).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpdateBankAccountRequest {
    /// The account's id.
    pub id: i64,
    /// The bank.
    pub bank_name: String,
    /// The branch, or empty.
    pub branch: String,
    /// The name on the account.
    pub account_name: String,
    /// The account number.
    pub account_number: String,
}

/// One bank account (M3-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankAccountInfo {
    /// The account's id.
    pub id: i64,
    /// The bank.
    pub bank_name: String,
    /// The branch, or empty.
    pub branch: String,
    /// The name on the account.
    pub account_name: String,
    /// The account number.
    pub account_number: String,
    /// `false` once deactivated.
    pub active: bool,
    /// `Active` or `Inactive`.
    pub status: String,
    /// `true` once its bank and number are fixed.
    pub used: bool,
}

/// The bank accounts, active ones first (M3-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankAccountsInfo {
    /// The accounts.
    pub accounts: Vec<BankAccountInfo>,
}

/// A line of undeposited money on hand, as typed (M3-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpeningLineInfo {
    /// What it is.
    pub description: String,
    /// `cash` or `check`.
    pub form: String,
    /// The amount, without the peso sign.
    pub amount: String,
}

/// A bank account's opening balance, as typed (M3-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpeningAccountInfo {
    /// The account's id.
    pub id: i64,
    /// The balance, without the peso sign.
    pub amount: String,
}

/// `preview_opening_balances` and `save_opening_balances` (M3-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpeningBalancesRequest {
    /// The start month, one of the `months` offered.
    pub start_month_id: i64,
    /// The undeposited money on hand.
    pub lines: Vec<OpeningLineInfo>,
    /// The balance of every bank account.
    pub accounts: Vec<OpeningAccountInfo>,
}

/// The opening balances and what the form offers (M3-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpeningBalancesInfo {
    /// `true` once saved.
    pub saved: bool,
    /// What to set up first, or empty.
    pub not_ready: String,
    /// Why they can no longer be corrected, or empty.
    pub locked: String,
    /// The months that can be the start month.
    pub months: Vec<ReceiptOption>,
    /// The saved start month, the only choice, or 0.
    pub start_month_id: i64,
    /// The saved start month in words, or empty.
    pub start_month: String,
    /// The undeposited money on hand.
    pub lines: Vec<OpeningLineInfo>,
    /// The balance of every bank account.
    pub accounts: Vec<OpeningAccountInfo>,
    /// The bank accounts, in the same order.
    pub account_labels: Vec<ReceiptOption>,
    /// The most lines of money on hand.
    pub max_lines: u32,
}

/// A label and an amount, formatted by Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LabelledAmount {
    /// What it is.
    pub label: String,
    /// The amount.
    pub amount: String,
}

/// What would be saved, to confirm (M3-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpeningPreviewInfo {
    /// The start month in words.
    pub start_month: String,
    /// Cash on hand.
    pub cash: String,
    /// Checks on hand.
    pub check: String,
    /// Each bank account and its balance.
    pub accounts: Vec<LabelledAmount>,
}

/// Money that is or can be deposited (M3-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositItemInfo {
    /// The key to send back when it is ticked.
    pub key: String,
    /// The RCD's number, or the opening line.
    pub description: String,
    /// The last day it covers, `YYYY-MM-DD`.
    pub date: String,
    /// `Cash` or `Checks`.
    pub form: String,
    /// The amount.
    pub amount: String,
}

/// What the deposit form offers (M3-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositFormInfo {
    /// What to set up first, or empty.
    pub not_ready: String,
    /// Today, `YYYY-MM-DD`, the latest date allowed.
    pub today: String,
    /// The first day of the start month, or empty.
    pub earliest: String,
    /// The active bank accounts.
    pub accounts: Vec<ReceiptOption>,
    /// Everything undeposited, oldest first.
    pub items: Vec<DepositItemInfo>,
}

/// `preview_deposit` and `post_deposit` (M3-03). The amount is never sent.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositRequest {
    /// The date on the slip, `YYYY-MM-DD`.
    pub date: String,
    /// The bank account.
    pub bank_account_id: i64,
    /// The slip's reference.
    pub reference: String,
    /// The keys of what was ticked.
    pub items: Vec<String>,
}

/// A checked deposit, before it is posted (M3-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositPreviewInfo {
    /// The date in words.
    pub date: String,
    /// The bank and account number.
    pub account: String,
    /// The slip's reference.
    pub reference: String,
    /// What it covers.
    pub items: Vec<DepositItemInfo>,
    /// The amount.
    pub total: String,
}

/// `list_deposits`: a page (M3-03).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListDepositsRequest {
    /// The page, from 1.
    pub page: u32,
}

/// `get_deposit`: which deposit (M3-03).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositIdRequest {
    /// The deposit's id.
    pub id: i64,
}

/// `cancel_deposit` (M3-03).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CancelDepositRequest {
    /// The deposit's id.
    pub id: i64,
    /// Why.
    pub reason: String,
}

/// One deposit in the list (M3-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositInfo {
    /// The deposit's id.
    pub id: i64,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The bank and account number.
    pub account: String,
    /// The slip's reference.
    pub reference: String,
    /// The amount.
    pub total: String,
    /// `Posted` or `Cancelled`.
    pub status: String,
    /// Why it was cancelled, or empty.
    pub reason: String,
    /// `true` while it is posted and its month is open.
    pub can_cancel: bool,
}

/// A page of deposits (M3-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositsInfo {
    /// The deposits, newest first.
    pub deposits: Vec<DepositInfo>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list.
    pub pages: u32,
    /// Deposits in the list.
    pub total: u32,
}

/// One deposit and what it covers (M3-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DepositDetailInfo {
    /// The deposit.
    pub deposit: DepositInfo,
    /// What it covers.
    pub items: Vec<DepositItemInfo>,
}

/// A posted deposit of an RCD (M3-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RcdDepositInfo {
    /// The deposit's id.
    pub id: i64,
    /// The bank and account number.
    pub account: String,
    /// The slip's reference.
    pub reference: String,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// How much of this RCD it covers.
    pub amount: String,
}

/// What the bank credit form offers (M3-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankCreditFormInfo {
    /// What to set up first, or empty.
    pub not_ready: String,
    /// Today, `YYYY-MM-DD`, the latest date allowed.
    pub today: String,
    /// The first day of the start month, or empty.
    pub earliest: String,
    /// The active bank accounts.
    pub bank_accounts: Vec<ReceiptOption>,
    /// Active income accounts.
    pub accounts: Vec<ReceiptOption>,
    /// Active funds, in menu order.
    pub funds: Vec<ReceiptOption>,
    /// The General Fund, or the first active fund.
    pub default_fund_id: Option<i64>,
    /// Most lines on one credit.
    pub max_lines: u32,
}

/// `preview_bank_credit` and `post_bank_credit` (M3-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankCreditRequest {
    /// The date the bank credited it, `YYYY-MM-DD`.
    pub date: String,
    /// The bank account.
    pub bank_account_id: i64,
    /// The bank's reference.
    pub reference: String,
    /// Who or what it is from.
    pub source: String,
    /// What it is for.
    pub lines: Vec<ReceiptLineRequest>,
}

/// A checked bank credit, before it is posted (M3-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankCreditPreviewInfo {
    /// The date in words.
    pub date: String,
    /// The bank and account number.
    pub account: String,
    /// The bank's reference.
    pub reference: String,
    /// Who or what it is from.
    pub source: String,
    /// What it is for.
    pub lines: Vec<LabelledAmount>,
    /// The amount.
    pub total: String,
}

/// `list_bank_credits`: a page (M3-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListBankCreditsRequest {
    /// The page, from 1.
    pub page: u32,
}

/// `get_bank_credit`: which credit (M3-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankCreditIdRequest {
    /// The credit's id.
    pub id: i64,
}

/// `cancel_bank_credit` (M3-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CancelBankCreditRequest {
    /// The credit's id.
    pub id: i64,
    /// Why.
    pub reason: String,
}

/// One bank credit in the list (M3-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankCreditInfo {
    /// The credit's id.
    pub id: i64,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The bank and account number.
    pub account: String,
    /// The bank's reference.
    pub reference: String,
    /// Who or what it is from.
    pub source: String,
    /// The amount.
    pub total: String,
    /// `Posted` or `Cancelled`.
    pub status: String,
    /// Why it was cancelled, or empty.
    pub reason: String,
    /// `true` while it is posted and its month is open.
    pub can_cancel: bool,
}

/// A page of bank credits (M3-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankCreditsInfo {
    /// The credits, newest first.
    pub credits: Vec<BankCreditInfo>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list.
    pub pages: u32,
    /// Credits in the list.
    pub total: u32,
}

/// One bank credit and what it is for (M3-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BankCreditDetailInfo {
    /// The credit.
    pub credit: BankCreditInfo,
    /// What it is for.
    pub lines: Vec<LabelledAmount>,
}

/// The cashbooks to choose from (M3-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CashbookFormInfo {
    /// What to set up first, or empty.
    pub not_ready: String,
    /// The months, newest first.
    pub months: Vec<ReceiptOption>,
    /// Every bank account, active ones first.
    pub accounts: Vec<ReceiptOption>,
}

/// `get_cashbook`: which one (M3-06). No amount is ever sent.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CashbookRequest {
    /// One of the `months` offered.
    pub month_id: i64,
    /// The bank account, or nothing for cash in treasury.
    pub bank_account_id: Option<i64>,
}

/// One entry of a cashbook (M3-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CashbookLineInfo {
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// What it is.
    pub particulars: String,
    /// The number of the RCD, slip or credit memo.
    pub reference: String,
    /// What came in, or empty.
    pub received: String,
    /// What went out, or empty.
    pub paid: String,
    /// The balance after it.
    pub balance: String,
}

/// One month of one cashbook (M3-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CashbookInfo {
    /// The month in words.
    pub month: String,
    /// The balance before the first entry.
    pub opening: String,
    /// The entries in order.
    pub lines: Vec<CashbookLineInfo>,
    /// Everything that came in.
    pub total_in: String,
    /// Everything that went out.
    pub total_out: String,
    /// The balance after the last entry.
    pub closing: String,
    /// The receipts that are not in an RCD yet, so not in this book, or
    /// empty.
    pub unreported: String,
    /// For the printout: the barangay's name.
    pub barangay_name: String,
    /// City or municipality.
    pub municipality: String,
    /// Province.
    pub province: String,
    /// The Treasurer who certifies it.
    pub treasurer_name: String,
    /// The bank and branch, or empty for cash in treasury.
    pub bank: String,
    /// The name the bank account is under, or empty.
    pub account_name: String,
    /// The bank account's number, or empty.
    pub account_number: String,
    /// The date the month was closed, in words, or empty while it is open.
    pub closed_on: String,
    /// Today, in words.
    pub printed_on: String,
}

/// One month of the cashbooks (M3-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MonthInfo {
    /// The accounting period's id.
    pub id: i64,
    /// The month in words.
    pub label: String,
    /// `Open` or `Closed`.
    pub status: String,
    /// Who closed or reopened it last, when and why, or empty.
    pub note: String,
    /// `true` if this user can close it next.
    pub can_close: bool,
    /// `true` if this user can reopen it.
    pub can_reopen: bool,
}

/// `list_months`, `close_month` and `reopen_month` (M3-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MonthsInfo {
    /// The months, newest first. Empty before the opening balances.
    pub months: Vec<MonthInfo>,
}

/// Which month to preview or close (M3-07).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MonthIdRequest {
    /// The accounting period's id.
    pub id: i64,
}

/// `preview_close_month`: what closing would save (M3-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ClosePreviewInfo {
    /// The month in words.
    pub month: String,
    /// What must be put right first. Empty when it can be closed.
    pub blocked: Vec<String>,
    /// What to check. It does not stop the closing.
    pub warnings: Vec<String>,
    /// The closing balance of each cashbook.
    pub balances: Vec<LabelledAmount>,
    /// The Treasurer's name its printout will show.
    pub treasurer_name: String,
}

/// `reopen_month` (M3-07).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReopenMonthRequest {
    /// The accounting period's id.
    pub id: i64,
    /// Why.
    pub reason: String,
}

/// What the Budget page offers (M5-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetFormInfo {
    /// What to set up first, or empty.
    pub not_ready: String,
    /// The fiscal years, newest first.
    pub years: Vec<ReceiptOption>,
    /// The year to show first: the current one, or the newest.
    pub year_id: i64,
    /// Today, `YYYY-MM-DD`, the latest ordinance date allowed.
    pub today: String,
    /// Active expense accounts, for a user who may change budgets.
    pub accounts: Vec<ReceiptOption>,
    /// Active funds, in menu order, for a user who may change budgets.
    pub funds: Vec<ReceiptOption>,
    /// The General Fund, or the first active fund.
    pub default_fund_id: Option<i64>,
    /// The expense classes, in the order of the statement.
    pub classes: Vec<AccountClassOption>,
    /// Where the money of a supplemental budget can come from.
    pub sources: Vec<AccountClassOption>,
}

/// The commands that take only a fiscal year (M5-03, M5-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetRequest {
    /// The fiscal year.
    pub fiscal_year_id: i64,
}

/// The commands that take only a budget (M5-02, M5-03).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetIdRequest {
    /// The budget.
    pub id: i64,
}

/// `save_budget_ordinance`: a draft's ordinance (M5-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaveBudgetOrdinanceRequest {
    /// The draft.
    pub id: i64,
    /// Its number, or empty for now.
    pub ordinance_number: String,
    /// Its date, `YYYY-MM-DD`, or empty for now.
    pub ordinance_date: String,
    /// The key of a supplemental budget's source of funds, or empty.
    pub funding_source: String,
}

/// `save_budget_item`: adds an item to a draft or replaces one (M5-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaveBudgetItemRequest {
    /// The draft.
    pub id: i64,
    /// The item to replace, or `null` to add one.
    pub item_id: Option<i64>,
    /// The expense account.
    pub account_id: i64,
    /// The fund.
    pub fund_id: i64,
    /// The key of the expense class.
    pub expense_class: String,
    /// The amount as typed, without a sign.
    pub amount: String,
    /// `true` if a supplemental budget takes the amount out of the item.
    pub reduces: bool,
}

/// `set_budget_item_continuing`: a posted item and its mark (M5-05).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetContinuingRequest {
    /// The posted budget item.
    pub id: i64,
    /// `true` to mark it, `false` to take the mark away.
    pub continuing: bool,
}

/// `remove_budget_item`: takes an item out of a draft (M5-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RemoveBudgetItemRequest {
    /// The draft.
    pub id: i64,
    /// The item.
    pub item_id: i64,
}

/// `cancel_budget`: the budget and why (M5-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CancelBudgetRequest {
    /// The budget.
    pub id: i64,
    /// Why it is cancelled.
    pub reason: String,
}

/// One budget item (M5-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetItemInfo {
    /// The item.
    pub id: i64,
    /// The expense account.
    pub account_id: i64,
    /// The fund.
    pub fund_id: i64,
    /// The key of the expense class.
    pub expense_class: String,
    /// The name of the expense class.
    pub class_label: String,
    /// The account's code and title.
    pub account: String,
    /// The fund's code.
    pub fund: String,
    /// The amount, for example `₱1,234.50`.
    pub amount: String,
    /// `true` if a supplemental budget takes the amount out of the item.
    pub reduces: bool,
    /// `true` if what is left at year end continues into the next year.
    pub continuing: bool,
}

/// Budget items added up (M5-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetTotalsInfo {
    /// Each expense class that has items.
    pub classes: Vec<LabelledAmount>,
    /// Each fund that has items.
    pub funds: Vec<LabelledAmount>,
    /// Everything.
    pub total: String,
    /// What is added.
    pub added: String,
    /// What is taken out, without a sign.
    pub reduced: String,
}

/// One annual or supplemental budget: a draft, posted or cancelled (M5-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetEntryInfo {
    /// The budget.
    pub id: i64,
    /// Its fiscal year.
    pub year: i32,
    /// `true` for a supplemental budget, `false` for an annual one.
    pub supplemental: bool,
    /// The key of a supplemental budget's source of funds, or empty.
    pub funding_source: String,
    /// The name of that source, or empty.
    pub funding_label: String,
    /// The ordinance number. A draft may still lack it.
    pub ordinance_number: String,
    /// The ordinance date, `YYYY-MM-DD`. A draft may still lack it.
    pub ordinance_date: String,
    /// How many items it has.
    pub item_count: u32,
    /// The sum of its items.
    pub total: String,
    /// `Draft`, `Posted` or `Cancelled`.
    pub status: String,
    /// Why it was cancelled, or empty.
    pub reason: String,
    /// `true` for a draft, if this user may change it.
    pub can_edit: bool,
    /// `true` for a posted budget, if this user may cancel it.
    pub can_cancel: bool,
    /// `true` for a cancelled budget, if this user may start a draft from it now.
    pub can_copy: bool,
}

/// What is left of an earlier year's continuing item (M5-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ContinuingItemInfo {
    /// The fiscal year it was appropriated in.
    pub year: i32,
    /// The item, with what is left of it.
    pub item: BudgetItemInfo,
}

/// `get_budget`: what is appropriated in a fiscal year (M5-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetInfo {
    /// Each posted budget item, by class, fund and account.
    pub items: Vec<BudgetItemInfo>,
    /// The items added up.
    pub totals: BudgetTotalsInfo,
    /// The year's annual budgets, newest first.
    pub entries: Vec<BudgetEntryInfo>,
    /// `true` if this user may start the annual budget now.
    pub can_start: bool,
    /// The year's supplemental budgets, newest first.
    pub supplementals: Vec<BudgetEntryInfo>,
    /// `true` if this user may start a supplemental budget now.
    pub can_start_supplemental: bool,
    /// `true` if this user may mark a posted item as continuing.
    pub can_mark: bool,
    /// What continues into this year from earlier ones. Not part of `totals`.
    pub continuing: Vec<ContinuingItemInfo>,
    /// The sum of `continuing`.
    pub continuing_total: String,
}

/// One budget with its items (M5-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetDetailInfo {
    /// The budget.
    pub entry: BudgetEntryInfo,
    /// Its items, by class, fund and account.
    pub items: Vec<BudgetItemInfo>,
    /// The items added up.
    pub totals: BudgetTotalsInfo,
}

/// `get_saob`: which statement (M5-06). No amount is ever sent.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaobRequest {
    /// The fiscal year.
    pub fiscal_year_id: i64,
    /// The last month it covers, 1 to 12, or 0 for the current one. A past
    /// year then ends in December and a later one in January.
    pub month: u32,
}

/// A row of amounts in the statement (M5-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaobAmountsInfo {
    /// From the annual budget.
    pub original: String,
    /// The net change by supplemental budgets.
    pub supplemental: String,
    /// Both together.
    pub total: String,
    /// What posted disbursement vouchers obligate.
    pub obligations: String,
    /// What is left.
    pub balance: String,
}

/// One budget item in the statement (M5-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaobItemInfo {
    /// The fiscal year it was appropriated in.
    pub year: i32,
    /// The account's code and title.
    pub account: String,
    /// The fund's short code.
    pub fund: String,
    /// Its amounts.
    pub amounts: SaobAmountsInfo,
}

/// One expense class in the statement (M5-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaobClassInfo {
    /// The class in words.
    pub label: String,
    /// Its items.
    pub items: Vec<SaobItemInfo>,
    /// Their sum.
    pub subtotal: SaobAmountsInfo,
}

/// The current year, or what continues from earlier ones (M5-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaobPartInfo {
    /// Each class that has items.
    pub classes: Vec<SaobClassInfo>,
    /// The sum of the classes.
    pub total: SaobAmountsInfo,
}

/// `get_saob`: the Statement of Appropriations, Obligations and Balances
/// (M5-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SaobInfo {
    /// The fiscal year.
    pub year: i32,
    /// The last month it covers, 1 to 12.
    pub month: u32,
    /// The months to choose from.
    pub months: Vec<ReceiptOption>,
    /// Its last day, in words.
    pub as_of: String,
    /// That the month has not ended yet, or empty.
    pub state: String,
    /// Why the obligations are zero.
    pub obligations_note: String,
    /// That the layout is provisional.
    pub layout_note: String,
    /// The year's own appropriations.
    pub current: SaobPartInfo,
    /// What continues from earlier years.
    pub continuing: SaobPartInfo,
    /// Both parts together.
    pub total: SaobAmountsInfo,
    /// For the printout: the barangay's name.
    pub barangay_name: String,
    /// City or municipality.
    pub municipality: String,
    /// Province.
    pub province: String,
    /// The Punong Barangay who notes it.
    pub punong_barangay_name: String,
    /// Today, in words.
    pub printed_on: String,
}

/// `get_voucher_form`: the date the budget items are for (M6-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherFormRequest {
    /// The voucher's date, `YYYY-MM-DD`, or empty for today.
    pub date: String,
}

/// What the voucher form offers (M6-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherFormInfo {
    /// What to set up first, or empty.
    pub not_ready: String,
    /// Today, `YYYY-MM-DD`, the latest date allowed.
    pub today: String,
    /// The first day of the start month, or empty.
    pub earliest: String,
    /// The active bank accounts.
    pub bank_accounts: Vec<ReceiptOption>,
    /// The active suppliers.
    pub suppliers: Vec<ReceiptOption>,
    /// The budget items of the date, each with what is left to obligate.
    pub items: Vec<ReceiptOption>,
    /// Why there are no budget items, or empty.
    pub items_note: String,
    /// Most budget items on one voucher.
    pub max_lines: u32,
}

/// One budget item of a voucher as typed (M6-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherLineRequest {
    /// The budget item.
    pub item_id: i64,
    /// The amount as typed.
    pub amount: String,
}

/// `preview_voucher` and `post_voucher` (M6-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherRequest {
    /// The date of the voucher and its check, `YYYY-MM-DD`.
    pub date: String,
    /// The supplier paid, or `null` for a typed payee.
    pub supplier_id: Option<i64>,
    /// A typed payee's name.
    pub payee_name: String,
    /// A typed payee's address, or empty.
    pub payee_address: String,
    /// A typed payee's TIN, or empty.
    pub payee_tin: String,
    /// What it is for.
    pub particulars: String,
    /// The bank account.
    pub bank_account_id: i64,
    /// The number printed on the check.
    pub check_number: String,
    /// What it is charged to.
    pub lines: Vec<VoucherLineRequest>,
}

/// A checked voucher, before it is posted (M6-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherPreviewInfo {
    /// The date in words.
    pub date: String,
    /// Who is paid.
    pub payee: String,
    /// The payee's address, or empty.
    pub address: String,
    /// The payee's TIN, or empty.
    pub tin: String,
    /// What it is for.
    pub particulars: String,
    /// The bank and account number.
    pub account: String,
    /// The check number.
    pub check_number: String,
    /// What it is charged to.
    pub lines: Vec<LabelledAmount>,
    /// The amount of the check.
    pub total: String,
    /// A warning if the check is more than the bank book balance, or empty.
    pub warning: String,
}

/// `list_vouchers`: what to search for, and the page (M6-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListVouchersRequest {
    /// Part of a number, payee, particulars or check number; empty lists all.
    pub query: String,
    /// The page, from 1.
    pub page: u32,
}

/// `get_voucher`: which voucher (M6-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherIdRequest {
    /// The voucher's id.
    pub id: i64,
}

/// `cancel_voucher` (M6-04).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CancelVoucherRequest {
    /// The voucher's id.
    pub id: i64,
    /// Why.
    pub reason: String,
}

/// `replace_check` (M6-07).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReplaceCheckRequest {
    /// The voucher's id.
    pub id: i64,
    /// The number of the new check.
    pub check_number: String,
    /// What happened to the old one.
    pub reason: String,
}

/// One voucher in the list (M6-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherInfo {
    /// The voucher's id.
    pub id: i64,
    /// The voucher number.
    pub number: String,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// Who is paid.
    pub payee: String,
    /// What it is for.
    pub particulars: String,
    /// The bank and account number.
    pub account: String,
    /// Its check, or the last one if it is cancelled.
    pub check_number: String,
    /// The amount.
    pub total: String,
    /// `Posted` or `Cancelled`.
    pub status: String,
    /// Why it was cancelled, or empty.
    pub reason: String,
}

/// A page of vouchers (M6-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VouchersInfo {
    /// The vouchers, newest first.
    pub vouchers: Vec<VoucherInfo>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list.
    pub pages: u32,
    /// Vouchers that match the search.
    pub total: u32,
    /// `true` if the user may post a voucher.
    pub can_post: bool,
}

/// One voucher, what it is charged to and its checks (M6-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoucherDetailInfo {
    /// The voucher.
    pub voucher: VoucherInfo,
    /// The payee's address, or empty.
    pub address: String,
    /// The payee's TIN, or empty.
    pub tin: String,
    /// What it is charged to.
    pub lines: Vec<LabelledAmount>,
    /// Its checks, the first one first.
    pub checks: Vec<CheckInfo>,
    /// `true` if the user may cancel it now.
    pub can_cancel: bool,
    /// `true` if the user may replace its check now.
    pub can_replace_check: bool,
}

/// `list_checks`: which checks (M6-07).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListChecksRequest {
    /// Only this bank account, or `null` for all.
    pub bank_account_id: Option<i64>,
    /// Only this month, or `null` for all.
    pub month_id: Option<i64>,
    /// The page, from 1.
    pub page: u32,
}

/// One check number used (M6-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CheckInfo {
    /// The check's id.
    pub id: i64,
    /// The date, `YYYY-MM-DD`.
    pub date: String,
    /// The number as printed.
    pub number: String,
    /// The bank and account number.
    pub account: String,
    /// The number of its voucher.
    pub voucher: String,
    /// Who it pays.
    pub payee: String,
    /// The amount written on it.
    pub amount: String,
    /// `Issued` or `Cancelled`.
    pub status: String,
    /// Why it was cancelled, or empty.
    pub reason: String,
}

/// The check register (M6-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CheckRegisterInfo {
    /// The bank accounts to choose from.
    pub accounts: Vec<ReceiptOption>,
    /// The months to choose from, newest first.
    pub months: Vec<ReceiptOption>,
    /// The checks, newest first.
    pub checks: Vec<CheckInfo>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the list.
    pub pages: u32,
    /// Issued checks on all pages.
    pub issued: u32,
    /// Cancelled checks on all pages.
    pub cancelled: u32,
    /// What the issued checks on all pages add up to.
    pub issued_total: String,
}

/// `list_suppliers`: what to search for (M6-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListSuppliersRequest {
    /// Part of a name or TIN; empty lists every supplier.
    pub query: String,
}

/// `create_supplier`: a new supplier as typed (M6-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateSupplierRequest {
    /// The name. The only field that is required.
    pub name: String,
    /// The address, or empty.
    pub address: String,
    /// The Taxpayer Identification Number, or empty.
    pub tin: String,
    /// The contact number, or empty.
    pub contact_number: String,
}

/// `update_supplier`: the supplier's id and its fields as typed (M6-02).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpdateSupplierRequest {
    /// The supplier's id.
    pub id: i64,
    /// The name.
    pub name: String,
    /// The address, or empty.
    pub address: String,
    /// The Taxpayer Identification Number, or empty.
    pub tin: String,
    /// The contact number, or empty.
    pub contact_number: String,
}

/// One supplier (M6-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SupplierInfo {
    /// The supplier's id.
    pub id: i64,
    /// The name.
    pub name: String,
    /// The address, or empty.
    pub address: String,
    /// The Taxpayer Identification Number, or empty.
    pub tin: String,
    /// The contact number, or empty.
    pub contact_number: String,
    /// `false` once deactivated.
    pub active: bool,
    /// `Active` or `Inactive`.
    pub status: String,
}

/// The Suppliers page (M6-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SuppliersInfo {
    /// The suppliers that match the search, active ones first, by name.
    pub suppliers: Vec<SupplierInfo>,
    /// How many suppliers exist in all.
    pub total: u32,
}

/// `list_audit_log`: a range of Philippine dates and a page (M1-13).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListAuditLogRequest {
    /// The first date, `YYYY-MM-DD`, or empty for no limit.
    pub from: String,
    /// The last date, `YYYY-MM-DD`, or empty for no limit.
    pub to: String,
    /// The page, from 1.
    pub page: u32,
}

/// One field of an audit entry's before and after values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AuditFieldInfo {
    /// The field name.
    pub name: String,
    /// The value before, empty if the field was not there.
    pub before: String,
    /// The value after, empty if the field was not there.
    pub after: String,
}

/// One audit entry, formatted by Rust (M1-13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AuditEntryInfo {
    /// Position in the chain.
    pub id: i64,
    /// Philippine date and time, `YYYY-MM-DD HH:MM:SS`.
    pub when: String,
    /// The username, or `System` for events with no signed-in user.
    pub user: String,
    /// What was done, `module.verb`.
    pub action: String,
    /// The record affected, for example `fund 3`.
    pub record: String,
    /// Each field before and after.
    pub fields: Vec<AuditFieldInfo>,
}

/// The audit log viewer (M1-13). Read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AuditLogInfo {
    /// The entries, newest first.
    pub entries: Vec<AuditEntryInfo>,
    /// The page shown, from 1.
    pub page: u32,
    /// Pages in the filtered list.
    pub pages: u32,
    /// Entries in the filtered list.
    pub total: u32,
    /// `true` if the audit chain passed its tamper check at startup.
    pub chain_intact: bool,
    /// The tamper check's result in plain language.
    pub chain_status: String,
}

/// The About page (M1-13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AboutInfo {
    /// The product name.
    pub app_name: String,
    /// The app version.
    pub version: String,
    /// The license note.
    pub license: String,
    /// How the app works offline.
    pub offline: String,
}

/// The signed-in user, without any password, hash or token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UserSummary {
    /// The user's id.
    pub id: i64,
    /// The username.
    pub username: String,
    /// The full name.
    pub full_name: String,
    /// The role key, for example `treasurer`.
    pub role: String,
    /// The role's name, for example `Treasurer`.
    pub role_name: String,
}

/// A feature that is on, for the sidebar and the About screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FeatureSummary {
    /// The key, `module.feature`.
    pub key: String,
    /// The requirement's name.
    pub name: String,
    /// `true` if it can be switched off locally.
    pub switchable: bool,
}

/// A page the signed-in user may open, in sidebar order (M1-09). Decided
/// in Rust by `treasurer_core::menu_for`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MenuEntry {
    /// The page's route key, for example `dashboard`.
    pub key: String,
    /// The label shown in the sidebar.
    pub label: String,
}

/// The signed-in session, as `login` and `get_session` return it. The UI
/// uses it to decide what to show; every command is still checked in Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SessionInfo {
    /// Who is signed in.
    pub user: UserSummary,
    /// The role's permission keys, `module.action`.
    pub permissions: Vec<String>,
    /// The features that are on.
    pub features: Vec<FeatureSummary>,
    /// `true` while the audit log failed its tamper check: records can be
    /// viewed, nothing can be changed.
    pub read_only: bool,
    /// `true` if the password must be changed before anything else.
    pub must_change_password: bool,
    /// Minutes of inactivity before the auto-lock.
    pub auto_lock_minutes: u32,
    /// The barangay's name for the header, or `null` until the barangay
    /// profile is set up.
    pub barangay_name: Option<String>,
    /// The pages this user may open, in sidebar order.
    pub menu: Vec<MenuEntry>,
    /// The app's text size, `normal` or `larger` (Display settings).
    pub text_size: String,
}

/// A widget on the dashboard (M1-15). Decided in Rust by
/// `treasurer_core::widgets_for`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WidgetEntry {
    /// The widget's key, which picks its component in the UI.
    pub key: String,
    /// The title shown above the widget.
    pub title: String,
}

/// The dashboard, as `get_dashboard` returns it (M1-15). It holds no
/// money and no records yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DashboardInfo {
    /// Today's date in the Philippines, `YYYY-MM-DD`.
    pub today: String,
    /// Today's date in words, for example `Friday, 18 December 2026`.
    pub today_label: String,
    /// The last backup's date and time in words, or `Never` (M4-03). `null`
    /// for a user who cannot make backups.
    pub last_backup: Option<String>,
    /// The widgets this user sees, in dashboard order. Empty until later
    /// milestones add widgets.
    pub widgets: Vec<WidgetEntry>,
}

/// The Backup page (M4-02, M4-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BackupInfo {
    /// The last backup's date and time in words, or `Never`.
    pub last_backup: String,
    /// The folder picked for backups since the app started, if any.
    pub folder: Option<String>,
    /// Fewest characters in a backup password.
    pub min_password_chars: u32,
}

/// `create_backup`: the password for this backup file. The folder is the one
/// picked with `choose_backup_folder`; it is never sent by the UI.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CreateBackupRequest {
    /// The backup password. It is not saved anywhere.
    #[cfg_attr(test, ts(type = "string"))]
    pub password: Secret,
}

/// A saved backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BackupResult {
    /// The new file's name.
    pub file_name: String,
    /// The Backup page after it.
    pub info: BackupInfo,
}

/// The backup file picked for a restore (M4-05, M4-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RestoreFileInfo {
    /// The file picked, if any.
    pub file: Option<String>,
}

/// `check_restore_file` and `check_recovery_file`: the password of the
/// backup file. The file is the one picked before; it is never sent by the
/// UI.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CheckRestoreRequest {
    /// The backup password. It is not saved anywhere.
    #[cfg_attr(test, ts(type = "string"))]
    pub password: Secret,
}

/// What a checked backup holds, for the user to confirm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RestorePreview {
    /// The backup file's name.
    pub file_name: String,
    /// The barangay the records belong to, or that its profile is not set up.
    pub barangay_name: String,
    /// Its city or municipality, and province, if known.
    pub place: Option<String>,
    /// Date and time of the newest entry in its audit log, in words.
    pub newest_record: String,
    /// `true` if it came from an older version and was upgraded.
    pub upgraded: bool,
    /// The folder where the records now on this computer will be kept, or
    /// `None` if there are none.
    pub kept_in: Option<String>,
}

/// `restore_backup` and `restore_recovery_file`: the user's confirmation.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RestoreRequest {
    /// Must be `true`: the user has seen the preview and confirmed.
    pub confirmed: bool,
}

/// A finished restore. Everyone must log in again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RestoreResult {
    /// Where the replaced records are kept, if there were any.
    pub kept: Option<String>,
}

/// Why a command was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum CommandErrorKind {
    /// The database could not be opened at startup.
    DatabaseUnavailable,
    /// Nobody is signed in.
    NotSignedIn,
    /// The session ended (logged out, locked, timed out, replaced or
    /// deactivated). Log in again.
    SessionEnded,
    /// The password must be changed first.
    PasswordChangeRequired,
    /// The feature is off or not licensed.
    FeatureUnavailable,
    /// The role does not allow this.
    PermissionDenied,
    /// The audit log failed its tamper check, so nothing can be changed.
    ReadOnly,
    /// Anything else; the message says what.
    Failed,
}

/// A refused or failed command. The message is plain language for the
/// user and never holds a secret, a path or an internal detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[error("{message}")]
pub struct CommandError {
    /// Why.
    pub kind: CommandErrorKind,
    /// What to tell the user.
    pub message: String,
}

impl CommandError {
    /// A refusal of `kind` with its standard message.
    pub fn new(kind: CommandErrorKind) -> Self {
        let message = match kind {
            CommandErrorKind::DatabaseUnavailable => {
                "The database is not open. Restart the app; if this continues, ask for help."
            }
            CommandErrorKind::NotSignedIn => "Log in first.",
            CommandErrorKind::SessionEnded => "Your session has ended. Log in again.",
            CommandErrorKind::PasswordChangeRequired => "Change your password first.",
            CommandErrorKind::FeatureUnavailable => {
                "This feature is not available with the current license and settings."
            }
            CommandErrorKind::PermissionDenied => "Your role does not allow this.",
            CommandErrorKind::ReadOnly => {
                "The audit log did not pass its tamper check, so nothing can be changed. \
                 Ask for help."
            }
            CommandErrorKind::Failed => "Something went wrong. Nothing was changed.",
        };
        Self {
            kind,
            message: message.to_owned(),
        }
    }
}

impl From<StorageError> for CommandError {
    fn from(error: StorageError) -> Self {
        let kind = match error {
            StorageError::PermissionDenied => CommandErrorKind::PermissionDenied,
            StorageError::SessionEnded => CommandErrorKind::SessionEnded,
            StorageError::AuditChainBroken => CommandErrorKind::ReadOnly,
            _ => CommandErrorKind::Failed,
        };
        // Storage messages are plain language and hold no secrets
        // (see error.rs).
        Self {
            kind,
            message: error.to_string(),
        }
    }
}

#[cfg(test)]
mod typescript {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use std::path::PathBuf;

    use ts_rs::{Config, TS};

    use super::*;

    /// Set to 1 to rewrite the generated file instead of checking it.
    const UPDATE_ENV: &str = "BTD_UPDATE_TYPESCRIPT";

    fn generated() -> String {
        let config = Config::new().with_large_int("number");
        let declarations = [
            LoginRequest::decl(&config),
            ChangePasswordRequest::decl(&config),
            RecoveryResetRequest::decl(&config),
            RecoveryResetResponse::decl(&config),
            CompleteSetupRequest::decl(&config),
            SetupResponse::decl(&config),
            SetFeatureEnabledRequest::decl(&config),
            SaveBarangayProfileRequest::decl(&config),
            SaveSignatoriesRequest::decl(&config),
            SaveNumberingRequest::decl(&config),
            SaveDisplayRequest::decl(&config),
            SaveSecuritySettingsRequest::decl(&config),
            CreateFiscalYearRequest::decl(&config),
            BarangayProfileInfo::decl(&config),
            SignatoriesInfo::decl(&config),
            NumberPatternInfo::decl(&config),
            SettingsInfo::decl(&config),
            SecuritySettingsInfo::decl(&config),
            PeriodInfo::decl(&config),
            FiscalYearInfo::decl(&config),
            FiscalYearsInfo::decl(&config),
            CreateFundRequest::decl(&config),
            UpdateFundRequest::decl(&config),
            SetActiveRequest::decl(&config),
            FundInfo::decl(&config),
            FundsInfo::decl(&config),
            FundTemplateResult::decl(&config),
            ListAccountsRequest::decl(&config),
            CreateAccountRequest::decl(&config),
            UpdateAccountRequest::decl(&config),
            AccountClassOption::decl(&config),
            AccountInfo::decl(&config),
            AccountsInfo::decl(&config),
            AccountSeedResult::decl(&config),
            CreateUserRequest::decl(&config),
            ChangeUserRoleRequest::decl(&config),
            UserIdRequest::decl(&config),
            RoleOption::decl(&config),
            UserInfo::decl(&config),
            UsersInfo::decl(&config),
            UserChangeResult::decl(&config),
            CreateBookletRequest::decl(&config),
            UpdateBookletRequest::decl(&config),
            BookletInfo::decl(&config),
            BookletsInfo::decl(&config),
            ReceiptOption::decl(&config),
            ReceiptBookletOption::decl(&config),
            ReceiptFormInfo::decl(&config),
            ReceiptLineRequest::decl(&config),
            ReceiptRequest::decl(&config),
            PreviewReceiptRequest::decl(&config),
            ReceiptPreviewLine::decl(&config),
            ReceiptPreviewInfo::decl(&config),
            PostReceiptRequest::decl(&config),
            CancelReceiptRequest::decl(&config),
            CancelUnusedReceiptRequest::decl(&config),
            CorrectReceiptRequest::decl(&config),
            ListReceiptsRequest::decl(&config),
            ReceiptLineInfo::decl(&config),
            ReceiptInfo::decl(&config),
            ReceiptsInfo::decl(&config),
            RcdRequest::decl(&config),
            ListRcdsRequest::decl(&config),
            RcdIdRequest::decl(&config),
            CancelRcdRequest::decl(&config),
            RcdFormInfo::decl(&config),
            RcdInfo::decl(&config),
            RcdsInfo::decl(&config),
            RcdReceiptInfo::decl(&config),
            RcdTotalInfo::decl(&config),
            RcdQuantityInfo::decl(&config),
            RcdBookletInfo::decl(&config),
            RcdReportInfo::decl(&config),
            RcdPreviewInfo::decl(&config),
            RcdDetailInfo::decl(&config),
            CreateBankAccountRequest::decl(&config),
            UpdateBankAccountRequest::decl(&config),
            BankAccountInfo::decl(&config),
            BankAccountsInfo::decl(&config),
            OpeningLineInfo::decl(&config),
            OpeningAccountInfo::decl(&config),
            OpeningBalancesRequest::decl(&config),
            OpeningBalancesInfo::decl(&config),
            LabelledAmount::decl(&config),
            OpeningPreviewInfo::decl(&config),
            DepositItemInfo::decl(&config),
            DepositFormInfo::decl(&config),
            DepositRequest::decl(&config),
            DepositPreviewInfo::decl(&config),
            ListDepositsRequest::decl(&config),
            DepositIdRequest::decl(&config),
            CancelDepositRequest::decl(&config),
            DepositInfo::decl(&config),
            DepositsInfo::decl(&config),
            DepositDetailInfo::decl(&config),
            RcdDepositInfo::decl(&config),
            BankCreditFormInfo::decl(&config),
            BankCreditRequest::decl(&config),
            BankCreditPreviewInfo::decl(&config),
            ListBankCreditsRequest::decl(&config),
            BankCreditIdRequest::decl(&config),
            CancelBankCreditRequest::decl(&config),
            BankCreditInfo::decl(&config),
            BankCreditsInfo::decl(&config),
            BankCreditDetailInfo::decl(&config),
            CashbookFormInfo::decl(&config),
            CashbookRequest::decl(&config),
            CashbookLineInfo::decl(&config),
            CashbookInfo::decl(&config),
            MonthInfo::decl(&config),
            MonthsInfo::decl(&config),
            MonthIdRequest::decl(&config),
            ClosePreviewInfo::decl(&config),
            ReopenMonthRequest::decl(&config),
            BudgetFormInfo::decl(&config),
            BudgetRequest::decl(&config),
            BudgetIdRequest::decl(&config),
            SaveBudgetOrdinanceRequest::decl(&config),
            SaveBudgetItemRequest::decl(&config),
            RemoveBudgetItemRequest::decl(&config),
            CancelBudgetRequest::decl(&config),
            BudgetItemInfo::decl(&config),
            BudgetTotalsInfo::decl(&config),
            BudgetEntryInfo::decl(&config),
            BudgetInfo::decl(&config),
            ContinuingItemInfo::decl(&config),
            SetContinuingRequest::decl(&config),
            BudgetDetailInfo::decl(&config),
            SaobRequest::decl(&config),
            SaobAmountsInfo::decl(&config),
            SaobItemInfo::decl(&config),
            SaobClassInfo::decl(&config),
            SaobPartInfo::decl(&config),
            SaobInfo::decl(&config),
            ListSuppliersRequest::decl(&config),
            CreateSupplierRequest::decl(&config),
            UpdateSupplierRequest::decl(&config),
            SupplierInfo::decl(&config),
            SuppliersInfo::decl(&config),
            VoucherFormRequest::decl(&config),
            VoucherFormInfo::decl(&config),
            VoucherLineRequest::decl(&config),
            VoucherRequest::decl(&config),
            VoucherPreviewInfo::decl(&config),
            ListVouchersRequest::decl(&config),
            VoucherIdRequest::decl(&config),
            CancelVoucherRequest::decl(&config),
            ReplaceCheckRequest::decl(&config),
            VoucherInfo::decl(&config),
            VouchersInfo::decl(&config),
            VoucherDetailInfo::decl(&config),
            ListChecksRequest::decl(&config),
            CheckInfo::decl(&config),
            CheckRegisterInfo::decl(&config),
            ListAuditLogRequest::decl(&config),
            AuditFieldInfo::decl(&config),
            AuditEntryInfo::decl(&config),
            AuditLogInfo::decl(&config),
            AboutInfo::decl(&config),
            UserSummary::decl(&config),
            FeatureSummary::decl(&config),
            MenuEntry::decl(&config),
            SessionInfo::decl(&config),
            WidgetEntry::decl(&config),
            DashboardInfo::decl(&config),
            BackupInfo::decl(&config),
            CreateBackupRequest::decl(&config),
            BackupResult::decl(&config),
            RestoreFileInfo::decl(&config),
            CheckRestoreRequest::decl(&config),
            RestorePreview::decl(&config),
            RestoreRequest::decl(&config),
            RestoreResult::decl(&config),
            CommandErrorKind::decl(&config),
            CommandError::decl(&config),
        ];
        let mut text = String::from(
            "// Generated from crates/storage/src/commands/types.rs by a test. Do not edit.\n\
             // To update: BTD_UPDATE_TYPESCRIPT=1 cargo test -p treasurer-storage --lib typescript\n",
        );
        for declaration in declarations {
            text.push_str("\nexport ");
            text.push_str(&declaration);
            text.push('\n');
        }
        text
    }

    #[test]
    fn generated_typescript_is_up_to_date() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/lib/api/generated/commands.ts");
        let expected = generated();
        if std::env::var_os(UPDATE_ENV).is_some_and(|value| value == "1") {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &expected).unwrap();
            return;
        }
        let committed = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if committed != expected {
            panic!(
                "src/lib/api/generated/commands.ts is out of date. Run: \
                 {UPDATE_ENV}=1 cargo test -p treasurer-storage --lib typescript"
            );
        }
    }
}
