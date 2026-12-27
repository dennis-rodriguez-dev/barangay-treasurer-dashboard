//! The app's commands (M1-08, decision 0007): the only way the UI reaches
//! the services. Each function here is what one Tauri command calls, in one
//! line, so the rules are tested here by CI rather than in the shell.
//!
//! Every command is in the [`table`] and runs through the [`guard`]: session,
//! then feature, then permission, then the service. Calling these functions
//! directly, without the UI, is refused in exactly the same way.

mod backup;
mod bank_credits;
mod budget;
mod cashbook;
mod collections;
mod deposits;
pub mod guard;
mod month_closing;
mod rcds;
mod restore;
mod saob;
mod suppliers;
pub mod table;
pub mod types;
mod vouchers;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::accounts::{AccountClass, AccountDetails, seed_accounts};
use treasurer_core::auth::{
    LOCKOUT_MINUTES, MAX_AUTO_LOCK_MINUTES, MAX_FAILED_ATTEMPTS, MIN_AUTO_LOCK_MINUTES,
};
use treasurer_core::auth::{Moment, TemporaryPassword};
use treasurer_core::funds::{FUND_TEMPLATE, FundDetails, template_fund};
use treasurer_core::periods::{last_creatable_year, month_name};
use treasurer_core::settings::number_preview;
use treasurer_core::{
    BarangayDetails, Entitlements, FIRST_FISCAL_YEAR, Feature, Role, SettingKey, Signatories,
    format_iso_date, format_long_date, format_percent, menu_for, parse_iso_date, percent_number,
    ph_date_of, to_ph_time, widgets_for,
};

pub use backup::{choose_backup_folder, create_backup, get_backup_info};
pub use bank_credits::{
    cancel_bank_credit, get_bank_credit, get_bank_credit_form, list_bank_credits, post_bank_credit,
    preview_bank_credit,
};
pub use budget::{
    cancel_budget, copy_cancelled_budget, discard_budget_draft, get_budget, get_budget_entry,
    get_budget_form, post_budget, preview_budget, remove_budget_item, save_budget_item,
    save_budget_ordinance, set_budget_item_continuing, start_annual_budget,
    start_supplemental_budget,
};
pub use cashbook::{get_cashbook, get_cashbook_form};
pub use collections::{
    cancel_receipt, cancel_unused_receipt, correct_receipt, create_or_booklet, get_receipt_form,
    list_or_booklets, list_receipts, post_receipt, preview_receipt, update_or_booklet,
};
pub use deposits::{
    cancel_deposit, create_bank_account, get_deposit, get_deposit_form, get_opening_balances,
    list_bank_accounts, list_deposits, post_deposit, preview_deposit, preview_opening_balances,
    save_opening_balances, set_bank_account_active, update_bank_account,
};
pub use guard::{Access, CommandContext, CommandSpec, Guarded, PublicAccess};
pub use month_closing::{close_month, list_months, preview_close_month, reopen_month};
pub use rcds::{cancel_rcd, get_rcd, get_rcd_form, list_rcds, post_rcd, preview_rcd};
pub use restore::{
    check_recovery_file, check_restore_file, choose_recovery_file, choose_restore_file,
    restore_backup, restore_recovery_file,
};
pub use saob::get_saob;
pub use suppliers::{create_supplier, list_suppliers, set_supplier_active, update_supplier};
pub use types::{
    AboutInfo, AccountClassOption, AccountInfo, AccountSeedResult, AccountsInfo, AuditEntryInfo,
    AuditFieldInfo, AuditLogInfo, BackupInfo, BackupResult, BankAccountInfo, BankAccountsInfo,
    BankCreditDetailInfo, BankCreditFormInfo, BankCreditIdRequest, BankCreditInfo,
    BankCreditPreviewInfo, BankCreditRequest, BankCreditsInfo, BarangayProfileInfo, BookletInfo,
    BookletsInfo, BudgetDetailInfo, BudgetEntryInfo, BudgetFormInfo, BudgetIdRequest, BudgetInfo,
    BudgetItemInfo, BudgetRequest, BudgetTotalsInfo, CancelBankCreditRequest, CancelBudgetRequest,
    CancelDepositRequest, CancelRcdRequest, CancelReceiptRequest, CancelUnusedReceiptRequest,
    CancelVoucherRequest, CashbookFormInfo, CashbookInfo, CashbookLineInfo, CashbookRequest,
    ChangePasswordRequest, ChangeUserRoleRequest, CheckInfo, CheckRegisterInfo,
    CheckRestoreRequest, ClosePreviewInfo, CommandError, CommandErrorKind, CompleteSetupRequest,
    ContinuingItemInfo, CorrectReceiptRequest, CreateAccountRequest, CreateBackupRequest,
    CreateBankAccountRequest, CreateBookletRequest, CreateFiscalYearRequest, CreateFundRequest,
    CreateSupplierRequest, CreateUserRequest, DashboardInfo, DepositDetailInfo, DepositFormInfo,
    DepositIdRequest, DepositInfo, DepositItemInfo, DepositPreviewInfo, DepositRequest,
    DepositsInfo, FeatureSummary, FiscalYearInfo, FiscalYearsInfo, FundInfo, FundTemplateResult,
    FundsInfo, LabelledAmount, ListAccountsRequest, ListAuditLogRequest, ListBankCreditsRequest,
    ListChecksRequest, ListDepositsRequest, ListRcdsRequest, ListReceiptsRequest,
    ListSuppliersRequest, ListVouchersRequest, LoginRequest, MenuEntry, MonthIdRequest, MonthInfo,
    MonthsInfo, NumberPatternInfo, OpeningAccountInfo, OpeningBalancesInfo, OpeningBalancesRequest,
    OpeningLineInfo, OpeningPreviewInfo, PeriodInfo, PostReceiptRequest, PreviewReceiptRequest,
    RcdBookletInfo, RcdDepositInfo, RcdDetailInfo, RcdFormInfo, RcdIdRequest, RcdInfo,
    RcdPreviewInfo, RcdQuantityInfo, RcdReceiptInfo, RcdReportInfo, RcdRequest, RcdTotalInfo,
    RcdsInfo, ReceiptBookletOption, ReceiptFormInfo, ReceiptInfo, ReceiptLineInfo,
    ReceiptLineRequest, ReceiptOption, ReceiptPreviewInfo, ReceiptPreviewLine, ReceiptRequest,
    ReceiptsInfo, RecoveryResetRequest, RecoveryResetResponse, RemoveBudgetItemRequest,
    ReopenMonthRequest, ReplaceCheckRequest, RestoreFileInfo, RestorePreview, RestoreRequest,
    RestoreResult, RoleOption, SaobAmountsInfo, SaobClassInfo, SaobInfo, SaobItemInfo,
    SaobPartInfo, SaobRequest, SaveBarangayProfileRequest, SaveBudgetItemRequest,
    SaveBudgetOrdinanceRequest, SaveDisplayRequest, SaveNumberingRequest,
    SaveSecuritySettingsRequest, SaveSignatoriesRequest, Secret, SecuritySettingsInfo, SessionInfo,
    SetActiveRequest, SetContinuingRequest, SetFeatureEnabledRequest, SettingsInfo, SetupResponse,
    SignatoriesInfo, SupplierInfo, SuppliersInfo, UpdateAccountRequest, UpdateBankAccountRequest,
    UpdateBookletRequest, UpdateFundRequest, UpdateSupplierRequest, UserChangeResult,
    UserIdRequest, UserInfo, UserSummary, UsersInfo, VoucherDetailInfo, VoucherFormInfo,
    VoucherFormRequest, VoucherIdRequest, VoucherInfo, VoucherLineRequest, VoucherPreviewInfo,
    VoucherRequest, VouchersInfo, WidgetEntry,
};
pub use vouchers::{
    cancel_voucher, get_voucher, get_voucher_form, list_checks, list_vouchers, post_voucher,
    preview_voucher, replace_check,
};

use crate::accounts::{
    Account, account_count, create_account as add_account, load_account_seed as load_seed,
    search_accounts, set_account_active as set_active_account, update_account as save_account,
};
use crate::audit::AuditChainStatus;
use crate::audit_viewer::{AuditDateRange, AuditListEntry, audit_page};
use crate::auth::{EndReason, Session};
use crate::error::StorageError;
use crate::features::load_entitlements;
use crate::fiscal_years::{
    FiscalYear, create_fiscal_year as create_year, list_fiscal_years as list_years,
};
use crate::funds::{
    Fund, create_fund as add_fund, list_funds as all_funds, load_fund_template as load_template,
    set_fund_active as set_active_fund, update_fund as save_fund,
};
use crate::profile::{get_profile, save_barangay_details, save_signatories as save_names};
use crate::settings::{save_settings, setting_value, setting_values};
use crate::setup::{FirstRunSetup, complete_first_run_setup as setup_first_run};
use crate::users::{
    Actor, NewUser, User, change_role, create_user as add_user, deactivate,
    list_users as all_users, reset_password,
};

/// `login`: logs in and returns the session. Any open session is replaced.
pub fn login(
    context: &mut CommandContext,
    request: LoginRequest,
    now: Moment,
) -> Result<SessionInfo, CommandError> {
    context.run_public(&table::LOGIN, |access| {
        let database = access
            .database
            .ok_or_else(|| CommandError::new(CommandErrorKind::DatabaseUnavailable))?;
        let session = access.authenticator.login(
            database,
            &request.username,
            request.password.expose(),
            now,
        )?;
        let entitlements = load_entitlements(database.connection(), access.licensed)?;
        let info = session_info(
            database.connection(),
            &session,
            session.user(),
            &entitlements,
        )?;
        *access.session = Some(session);
        Ok(info)
    })
}

/// `reset_password_with_recovery_code`: sets a new password for an
/// Administrator with the printed recovery code, and returns the new code
/// to print. Does not log in.
pub fn reset_password_with_recovery_code(
    context: &mut CommandContext,
    request: RecoveryResetRequest,
    now: Moment,
) -> Result<RecoveryResetResponse, CommandError> {
    context.run_public(&table::RESET_PASSWORD_WITH_RECOVERY_CODE, |access| {
        let database = access
            .database
            .ok_or_else(|| CommandError::new(CommandErrorKind::DatabaseUnavailable))?;
        let code = access.authenticator.reset_with_recovery_code(
            database,
            &request.username,
            request.recovery_code.expose(),
            request.new_password.expose(),
            now,
        )?;
        Ok(RecoveryResetResponse {
            new_recovery_code: code.for_printing().to_string(),
        })
    })
}

/// `complete_first_run_setup`: saves the barangay profile and creates the
/// first Administrator in one audited write (refused once any Administrator
/// exists), then signs them in and returns the recovery code to print.
pub fn complete_first_run_setup(
    context: &mut CommandContext,
    request: CompleteSetupRequest,
    now: Moment,
) -> Result<SetupResponse, CommandError> {
    context.run_public(&table::COMPLETE_FIRST_RUN_SETUP, |access| {
        let database = access
            .database
            .ok_or_else(|| CommandError::new(CommandErrorKind::DatabaseUnavailable))?;
        let barangay = BarangayDetails {
            barangay_name: request.barangay_name,
            municipality: request.municipality,
            province: request.province,
            region: request.region,
            address: request.address,
            contact: request.contact,
        };
        let created = setup_first_run(
            database,
            access.authenticator.hasher(),
            &FirstRunSetup {
                barangay: &barangay,
                username: &request.username,
                full_name: &request.full_name,
                password: request.password.expose(),
            },
            now.utc,
        )?;
        let recovery_code = created
            .recovery_code
            .ok_or_else(|| CommandError::new(CommandErrorKind::Failed))?
            .for_printing()
            .to_string();
        let session = access.authenticator.login(
            database,
            &request.username,
            request.password.expose(),
            now,
        )?;
        let entitlements = load_entitlements(database.connection(), access.licensed)?;
        let info = session_info(
            database.connection(),
            &session,
            session.user(),
            &entitlements,
        )?;
        *access.session = Some(session);
        Ok(SetupResponse {
            session: info,
            recovery_code,
        })
    })
}

/// `get_session`: who is signed in, their permissions and the features that
/// are on. Does not postpone the auto-lock.
pub fn get_session(context: &mut CommandContext, now: Moment) -> Result<SessionInfo, CommandError> {
    context.run(&table::GET_SESSION, now, |guarded| {
        session_info(
            guarded.database.connection(),
            guarded.session,
            &guarded.user,
            &guarded.entitlements,
        )
    })
}

/// `logout`: ends the session.
pub fn logout(context: &mut CommandContext, now: Moment) -> Result<(), CommandError> {
    context.run(&table::LOGOUT, now, |_| Ok(()))?;
    context.end_session(EndReason::Logout, now)
}

/// `lock`: ends the session as locked. Unlocking is a new login.
pub fn lock(context: &mut CommandContext, now: Moment) -> Result<(), CommandError> {
    context.run(&table::LOCK, now, |_| Ok(()))?;
    context.end_session(EndReason::Locked, now)
}

/// `change_password`: changes the signed-in user's own password.
pub fn change_password(
    context: &mut CommandContext,
    request: ChangePasswordRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CHANGE_PASSWORD, now, |guarded| {
        Ok(guarded.authenticator.change_password(
            guarded.database,
            guarded.session,
            request.current_password.expose(),
            request.new_password.expose(),
            now,
        )?)
    })
}

/// `record_activity`: real keyboard or mouse input in the UI. The guard
/// records it as activity, postponing the auto-lock; nothing else happens.
pub fn record_activity(context: &mut CommandContext, now: Moment) -> Result<(), CommandError> {
    context.run(&table::RECORD_ACTIVITY, now, |_| Ok(()))
}

/// `get_dashboard`: today's date in Philippine time and the widgets this
/// user sees (`dashboard.view`). Reads and changes no data, writes no audit
/// entry and does not postpone the auto-lock.
pub fn get_dashboard(
    context: &mut CommandContext,
    now: Moment,
) -> Result<DashboardInfo, CommandError> {
    context.run(&table::GET_DASHBOARD, now, |guarded| {
        let today = ph_date_of(now.utc);
        Ok(DashboardInfo {
            today: format_iso_date(today),
            today_label: format_long_date(today),
            last_backup: backup::dashboard_label(
                guarded.database.connection(),
                guarded.user.role,
                &guarded.entitlements,
            )?,
            widgets: widgets_for(guarded.user.role, &guarded.entitlements)
                .into_iter()
                .map(|widget| WidgetEntry {
                    key: widget.key().to_owned(),
                    title: widget.title().to_owned(),
                })
                .collect(),
        })
    })
}

/// `set_feature_enabled`: turns an optional feature on or off
/// (`settings.manage`).
pub fn set_feature_enabled(
    context: &mut CommandContext,
    request: SetFeatureEnabledRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::SET_FEATURE_ENABLED, now, |guarded| {
        let feature = Feature::from_key(&request.feature_key).ok_or_else(|| CommandError {
            kind: CommandErrorKind::Failed,
            message: "This feature does not exist in this version of the app. Nothing was changed."
                .to_owned(),
        })?;
        Ok(crate::features::set_feature_enabled(
            guarded.database,
            &guarded.actor,
            guarded.licensed,
            feature,
            request.enabled,
            now.utc,
        )?)
    })
}

/// `get_settings`: the Barangay profile, Signatories, Numbering and Display
/// tabs (`settings.manage`). Reads only; not activity.
pub fn get_settings(
    context: &mut CommandContext,
    now: Moment,
) -> Result<SettingsInfo, CommandError> {
    context.run(&table::GET_SETTINGS, now, |guarded| {
        settings_info(guarded.database.connection())
    })
}

/// `save_barangay_profile`: saves the barangay's name and location; the
/// first save creates the profile. Returns the updated tabs.
pub fn save_barangay_profile(
    context: &mut CommandContext,
    request: SaveBarangayProfileRequest,
    now: Moment,
) -> Result<SettingsInfo, CommandError> {
    context.run(&table::SAVE_BARANGAY_PROFILE, now, |guarded| {
        let details = BarangayDetails {
            barangay_name: request.barangay_name,
            municipality: request.municipality,
            province: request.province,
            region: request.region,
            address: request.address,
            contact: request.contact,
        };
        save_barangay_details(guarded.database, &guarded.actor, &details, now.utc)?;
        settings_info(guarded.database.connection())
    })
}

/// `save_signatories`: saves the two signatories. The profile must exist.
pub fn save_signatories(
    context: &mut CommandContext,
    request: SaveSignatoriesRequest,
    now: Moment,
) -> Result<SettingsInfo, CommandError> {
    context.run(&table::SAVE_SIGNATORIES, now, |guarded| {
        let names = Signatories {
            punong_barangay_name: request.punong_barangay_name,
            treasurer_name: request.treasurer_name,
        };
        save_names(guarded.database, &guarded.actor, &names, now.utc)?;
        settings_info(guarded.database.connection())
    })
}

/// `save_numbering`: saves the provisional RCD and DV number patterns.
pub fn save_numbering(
    context: &mut CommandContext,
    request: SaveNumberingRequest,
    now: Moment,
) -> Result<SettingsInfo, CommandError> {
    context.run(&table::SAVE_NUMBERING, now, |guarded| {
        save_settings(
            guarded.database,
            &guarded.actor,
            &[
                (SettingKey::RcdNumberPattern, request.rcd_pattern.as_str()),
                (
                    SettingKey::RcdSerialDigits,
                    request.rcd_serial_digits.as_str(),
                ),
                (SettingKey::DvNumberPattern, request.dv_pattern.as_str()),
                (
                    SettingKey::DvSerialDigits,
                    request.dv_serial_digits.as_str(),
                ),
            ],
            now.utc,
        )?;
        settings_info(guarded.database.connection())
    })
}

/// `save_display`: saves the text size.
pub fn save_display(
    context: &mut CommandContext,
    request: SaveDisplayRequest,
    now: Moment,
) -> Result<SettingsInfo, CommandError> {
    context.run(&table::SAVE_DISPLAY, now, |guarded| {
        save_settings(
            guarded.database,
            &guarded.actor,
            &[(SettingKey::TextSize, request.text_size.as_str())],
            now.utc,
        )?;
        settings_info(guarded.database.connection())
    })
}

/// `get_security_settings`: the auto-lock time and the fixed lockout rule.
pub fn get_security_settings(
    context: &mut CommandContext,
    now: Moment,
) -> Result<SecuritySettingsInfo, CommandError> {
    context.run(&table::GET_SECURITY_SETTINGS, now, |guarded| {
        security_info(guarded.database.connection())
    })
}

/// `save_security_settings`: saves the auto-lock time. It applies from the
/// next sign-in; open sessions keep theirs.
pub fn save_security_settings(
    context: &mut CommandContext,
    request: SaveSecuritySettingsRequest,
    now: Moment,
) -> Result<SecuritySettingsInfo, CommandError> {
    context.run(&table::SAVE_SECURITY_SETTINGS, now, |guarded| {
        save_settings(
            guarded.database,
            &guarded.actor,
            &[(
                SettingKey::AutoLockMinutes,
                request.auto_lock_minutes.as_str(),
            )],
            now.utc,
        )?;
        security_info(guarded.database.connection())
    })
}

/// `list_fiscal_years`: every fiscal year with its periods, and the range
/// of years that can be created (`fiscal_years.manage`). Not activity.
pub fn list_fiscal_years(
    context: &mut CommandContext,
    now: Moment,
) -> Result<FiscalYearsInfo, CommandError> {
    context.run(&table::LIST_FISCAL_YEARS, now, |guarded| {
        fiscal_years_info(guarded.database.connection(), now)
    })
}

/// `create_fiscal_year`: creates a year with its 12 open periods and
/// returns the updated list.
pub fn create_fiscal_year(
    context: &mut CommandContext,
    request: CreateFiscalYearRequest,
    now: Moment,
) -> Result<FiscalYearsInfo, CommandError> {
    context.run(&table::CREATE_FISCAL_YEAR, now, |guarded| {
        create_year(guarded.database, &guarded.actor, request.year, now.utc)?;
        fiscal_years_info(guarded.database.connection(), now)
    })
}

/// `list_funds`: every fund, formatted (`funds.manage`). Not activity.
pub fn list_funds(context: &mut CommandContext, now: Moment) -> Result<FundsInfo, CommandError> {
    context.run(&table::LIST_FUNDS, now, |guarded| {
        funds_info(guarded.database.connection())
    })
}

/// `create_fund`: adds a fund and returns the updated list.
pub fn create_fund(
    context: &mut CommandContext,
    request: CreateFundRequest,
    now: Moment,
) -> Result<FundsInfo, CommandError> {
    context.run(&table::CREATE_FUND, now, |guarded| {
        let details = FundDetails {
            code: request.code,
            name: request.name,
            set_aside: request.set_aside,
        };
        add_fund(guarded.database, &guarded.actor, &details, now.utc)?;
        funds_info(guarded.database.connection())
    })
}

/// `update_fund`: saves a fund's code (while unused), name and percentage.
pub fn update_fund(
    context: &mut CommandContext,
    request: UpdateFundRequest,
    now: Moment,
) -> Result<FundsInfo, CommandError> {
    context.run(&table::UPDATE_FUND, now, |guarded| {
        let details = FundDetails {
            code: request.code,
            name: request.name,
            set_aside: request.set_aside,
        };
        save_fund(
            guarded.database,
            &guarded.actor,
            request.id,
            &details,
            now.utc,
        )?;
        funds_info(guarded.database.connection())
    })
}

/// `set_fund_active`: deactivates or reactivates a fund.
pub fn set_fund_active(
    context: &mut CommandContext,
    request: SetActiveRequest,
    now: Moment,
) -> Result<FundsInfo, CommandError> {
    context.run(&table::SET_FUND_ACTIVE, now, |guarded| {
        set_active_fund(
            guarded.database,
            &guarded.actor,
            request.id,
            request.active,
            now.utc,
        )?;
        funds_info(guarded.database.connection())
    })
}

/// `load_fund_template`: adds the missing standard funds.
pub fn load_fund_template(
    context: &mut CommandContext,
    now: Moment,
) -> Result<FundTemplateResult, CommandError> {
    context.run(&table::LOAD_FUND_TEMPLATE, now, |guarded| {
        let added = load_template(guarded.database, &guarded.actor, now.utc)?;
        Ok(FundTemplateResult {
            added: u32::try_from(added).unwrap_or(u32::MAX),
            funds: funds_info(guarded.database.connection())?,
        })
    })
}

fn funds_info(connection: &Connection) -> Result<FundsInfo, CommandError> {
    let funds = all_funds(connection)?;
    let template_missing = FUND_TEMPLATE
        .iter()
        .filter(|template| !funds.iter().any(|fund| fund.code == template.code))
        .count();
    Ok(FundsInfo {
        funds: funds.into_iter().map(fund_info).collect(),
        template_missing: u32::try_from(template_missing).unwrap_or(u32::MAX),
    })
}

fn fund_info(fund: Fund) -> FundInfo {
    let template = template_fund(&fund.code);
    let text = |pick: fn(&treasurer_core::funds::TemplateFund) -> &'static str| {
        template.map(pick).unwrap_or_default().to_owned()
    };
    FundInfo {
        set_aside: format_percent(fund.set_aside_bp),
        set_aside_input: percent_number(fund.set_aside_bp),
        calculation_base: text(|t| t.calculation_base),
        kind: text(|t| t.kind),
        legal_reference: text(|t| t.legal_reference),
        status: active_label(fund.is_active),
        active: fund.is_active,
        used: fund.is_used,
        id: fund.id,
        code: fund.code,
        name: fund.name,
    }
}

fn active_label(active: bool) -> String {
    if active { "Active" } else { "Inactive" }.to_owned()
}

/// `list_accounts`: the accounts whose code or title contains the query
/// (`accounts.manage`). Not activity.
pub fn list_accounts(
    context: &mut CommandContext,
    request: ListAccountsRequest,
    now: Moment,
) -> Result<AccountsInfo, CommandError> {
    context.run(&table::LIST_ACCOUNTS, now, |guarded| {
        let connection = guarded.database.connection();
        let accounts = search_accounts(connection, &request.query)?;
        let existing: std::collections::HashSet<String> = {
            let mut statement = connection
                .prepare("SELECT code FROM accounts")
                .map_err(crate::error::StorageError::from)?;
            statement
                .query_map([], |row| row.get(0))
                .and_then(|rows| rows.collect())
                .map_err(crate::error::StorageError::from)?
        };
        let missing = seed_accounts()
            .map_err(crate::error::StorageError::from)?
            .iter()
            .filter(|seed| !existing.contains(&seed.code))
            .count();
        Ok(AccountsInfo {
            accounts: accounts.into_iter().map(account_info).collect(),
            total: u32::try_from(account_count(connection)?).unwrap_or(u32::MAX),
            seed_missing: u32::try_from(missing).unwrap_or(u32::MAX),
            classes: AccountClass::ALL
                .into_iter()
                .map(|class| AccountClassOption {
                    key: class.key().to_owned(),
                    label: class.label().to_owned(),
                })
                .collect(),
        })
    })
}

/// `create_account`: adds an account.
pub fn create_account(
    context: &mut CommandContext,
    request: CreateAccountRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CREATE_ACCOUNT, now, |guarded| {
        let details = AccountDetails {
            code: request.code,
            title: request.title,
            account_class: request.account_class,
        };
        add_account(guarded.database, &guarded.actor, &details, now.utc)?;
        Ok(())
    })
}

/// `update_account`: saves an account's title, and its code and class
/// while it is unused.
pub fn update_account(
    context: &mut CommandContext,
    request: UpdateAccountRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::UPDATE_ACCOUNT, now, |guarded| {
        let details = AccountDetails {
            code: request.code,
            title: request.title,
            account_class: request.account_class,
        };
        save_account(
            guarded.database,
            &guarded.actor,
            request.id,
            &details,
            now.utc,
        )?;
        Ok(())
    })
}

/// `set_account_active`: deactivates or reactivates an account.
pub fn set_account_active(
    context: &mut CommandContext,
    request: SetActiveRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::SET_ACCOUNT_ACTIVE, now, |guarded| {
        set_active_account(
            guarded.database,
            &guarded.actor,
            request.id,
            request.active,
            now.utc,
        )?;
        Ok(())
    })
}

/// `load_account_seed`: adds the missing accounts of the standard list.
pub fn load_account_seed(
    context: &mut CommandContext,
    now: Moment,
) -> Result<AccountSeedResult, CommandError> {
    context.run(&table::LOAD_ACCOUNT_SEED, now, |guarded| {
        let added = load_seed(guarded.database, &guarded.actor, now.utc)?;
        Ok(AccountSeedResult {
            added: u32::try_from(added).unwrap_or(u32::MAX),
        })
    })
}

fn account_info(account: Account) -> AccountInfo {
    AccountInfo {
        account_class: account.class.key().to_owned(),
        class_label: account.class.label().to_owned(),
        status: active_label(account.is_active),
        active: account.is_active,
        used: account.is_used,
        id: account.id,
        code: account.code,
        title: account.title,
    }
}

/// `list_users`: every account, with what the Administrator may do to each
/// (`users.manage`). Not activity.
pub fn list_users(context: &mut CommandContext, now: Moment) -> Result<UsersInfo, CommandError> {
    context.run(&table::LIST_USERS, now, |guarded| {
        users_info(guarded.database.connection(), &guarded.actor)
    })
}

/// `create_user`: adds an Administrator or Treasurer account. The app makes
/// its temporary password, which must be changed at the first login, and
/// an Administrator also gets a recovery code to print.
pub fn create_user(
    context: &mut CommandContext,
    request: CreateUserRequest,
    now: Moment,
) -> Result<UserChangeResult, CommandError> {
    context.run(&table::CREATE_USER, now, |guarded| {
        let role = role_from_key(&request.role)?;
        let temporary = TemporaryPassword::generate().map_err(StorageError::from)?;
        let details = NewUser {
            username: &request.username,
            full_name: &request.full_name,
            role,
            password: temporary.as_str(),
        };
        let created = add_user(
            guarded.database,
            guarded.authenticator.hasher(),
            &guarded.actor,
            &details,
        )?;
        Ok(UserChangeResult {
            users: users_info(guarded.database.connection(), &guarded.actor)?,
            username: created.user.username,
            temporary_password: Some(temporary.as_str().to_owned()),
            recovery_code: created
                .recovery_code
                .map(|code| code.for_printing().to_string()),
        })
    })
}

/// `change_user_role`: gives an account the Administrator or Treasurer
/// role. A new Administrator gets a recovery code to print.
pub fn change_user_role(
    context: &mut CommandContext,
    request: ChangeUserRoleRequest,
    now: Moment,
) -> Result<UserChangeResult, CommandError> {
    context.run(&table::CHANGE_USER_ROLE, now, |guarded| {
        let role = role_from_key(&request.role)?;
        let code = change_role(
            guarded.database,
            guarded.authenticator.hasher(),
            &guarded.actor,
            request.id,
            role,
        )?;
        let connection = guarded.database.connection();
        Ok(UserChangeResult {
            users: users_info(connection, &guarded.actor)?,
            username: crate::users::get_user(connection, request.id)?.username,
            temporary_password: None,
            recovery_code: code.map(|code| code.for_printing().to_string()),
        })
    })
}

/// `reset_user_password`: gives a non-Administrator account a new
/// temporary password, shown once. Changes only the account and its
/// sessions.
pub fn reset_user_password(
    context: &mut CommandContext,
    request: UserIdRequest,
    now: Moment,
) -> Result<UserChangeResult, CommandError> {
    context.run(&table::RESET_USER_PASSWORD, now, |guarded| {
        let temporary = reset_password(
            guarded.database,
            guarded.authenticator.hasher(),
            &guarded.actor,
            request.id,
            now.utc,
        )?;
        let connection = guarded.database.connection();
        Ok(UserChangeResult {
            users: users_info(connection, &guarded.actor)?,
            username: crate::users::get_user(connection, request.id)?.username,
            temporary_password: Some(temporary.as_str().to_owned()),
            recovery_code: None,
        })
    })
}

/// `deactivate_user`: deactivates an account and ends its session.
pub fn deactivate_user(
    context: &mut CommandContext,
    request: UserIdRequest,
    now: Moment,
) -> Result<UsersInfo, CommandError> {
    context.run(&table::DEACTIVATE_USER, now, |guarded| {
        deactivate(guarded.database, &guarded.actor, request.id)?;
        users_info(guarded.database.connection(), &guarded.actor)
    })
}

/// `list_audit_log`: one page of the audit log, newest first
/// (`audit.view`). Read-only, so it also works while the database is
/// read-only. Not activity.
pub fn list_audit_log(
    context: &mut CommandContext,
    request: ListAuditLogRequest,
    now: Moment,
) -> Result<AuditLogInfo, CommandError> {
    context.run(&table::LIST_AUDIT_LOG, now, |guarded| {
        let date = |text: &str| -> Result<Option<NaiveDate>, CommandError> {
            let text = text.trim();
            if text.is_empty() {
                Ok(None)
            } else {
                Ok(Some(parse_iso_date(text).map_err(StorageError::from)?))
            }
        };
        let range = AuditDateRange {
            from: date(&request.from)?,
            to: date(&request.to)?,
        };
        let page = audit_page(
            guarded.database.connection(),
            &guarded.actor,
            range,
            request.page,
        )?;
        let (chain_intact, chain_status) = match guarded.database.audit_status() {
            AuditChainStatus::Intact { .. } => (
                true,
                "The audit log passed its tamper check when the app started.".to_owned(),
            ),
            AuditChainStatus::Broken(problem) => (
                false,
                format!(
                    "The audit log failed its tamper check: {}. Nothing can be changed until \
                     this is resolved.",
                    problem.description()
                ),
            ),
            AuditChainStatus::NotChecked => (
                false,
                "The audit log has not passed its tamper check yet.".to_owned(),
            ),
        };
        Ok(AuditLogInfo {
            entries: page.entries.into_iter().map(audit_entry_info).collect(),
            page: page.page,
            pages: page.pages,
            total: u32::try_from(page.total).unwrap_or(u32::MAX),
            chain_intact,
            chain_status,
        })
    })
}

/// `get_about`: the app version and license note. Not activity.
pub fn get_about(context: &mut CommandContext, now: Moment) -> Result<AboutInfo, CommandError> {
    context.run(&table::GET_ABOUT, now, |_| {
        Ok(AboutInfo {
            app_name: "Barangay Treasurer Dashboard".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            license: "Development license, not for sale.".to_owned(),
            offline: "Works fully offline. Your records stay encrypted on this computer, and \
                      nothing is sent over the internet."
                .to_owned(),
        })
    })
}

fn role_from_key(key: &str) -> Result<Role, CommandError> {
    Role::from_key(key).ok_or_else(|| {
        StorageError::InvalidUserDetails {
            field: "role",
            reason: "choose Administrator or Treasurer",
        }
        .into()
    })
}

fn users_info(connection: &Connection, actor: &Actor) -> Result<UsersInfo, CommandError> {
    let users = all_users(connection)?
        .into_iter()
        .map(|user| {
            let is_you = user.id == actor.user_id;
            let open = user.is_active && !is_you;
            UserInfo {
                status: if !user.is_active {
                    "Deactivated"
                } else if user.must_change_password {
                    "Must change password"
                } else {
                    "Active"
                }
                .to_owned(),
                is_you,
                can_reset_password: open && user.role != Role::Administrator,
                can_change_role: open,
                can_deactivate: open,
                id: user.id,
                role: user.role.key().to_owned(),
                role_name: user.role.name().to_owned(),
                username: user.username,
                full_name: user.full_name,
            }
        })
        .collect();
    Ok(UsersInfo {
        users,
        roles: Role::ASSIGNABLE
            .into_iter()
            .map(|role| RoleOption {
                key: role.key().to_owned(),
                name: role.name().to_owned(),
            })
            .collect(),
    })
}

fn audit_entry_info(entry: AuditListEntry) -> AuditEntryInfo {
    let when = DateTime::parse_from_rfc3339(&entry.occurred_at).map_or_else(
        |_| entry.occurred_at.clone(),
        |time| {
            to_ph_time(time.with_timezone(&Utc))
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        },
    );
    let record = match &entry.entity_id {
        Some(id) => format!("{} {id}", entry.entity_type),
        None => entry.entity_type.clone(),
    };
    AuditEntryInfo {
        id: entry.id,
        when,
        user: entry.username.unwrap_or_else(|| "System".to_owned()),
        action: entry.action,
        record,
        fields: entry
            .fields
            .into_iter()
            .map(|field| AuditFieldInfo {
                name: field.name,
                before: field.before.unwrap_or_default(),
                after: field.after.unwrap_or_default(),
            })
            .collect(),
    }
}

fn settings_info(connection: &Connection) -> Result<SettingsInfo, CommandError> {
    let profile = get_profile(connection)?;
    let values = setting_values(connection)?;
    let value = |setting: SettingKey| values.get(&setting).cloned().unwrap_or_default();
    let numbering = |pattern: SettingKey, digits: SettingKey| {
        let (pattern, digits) = (value(pattern), value(digits));
        NumberPatternInfo {
            preview: number_preview(&pattern, &digits),
            serial_digits: digits.parse().unwrap_or_default(),
            pattern,
        }
    };
    Ok(SettingsInfo {
        signatories: SignatoriesInfo {
            punong_barangay_name: profile
                .as_ref()
                .map(|p| p.signatories.punong_barangay_name.clone())
                .unwrap_or_default(),
            treasurer_name: profile
                .as_ref()
                .map(|p| p.signatories.treasurer_name.clone())
                .unwrap_or_default(),
        },
        profile: profile.map(|p| BarangayProfileInfo {
            barangay_name: p.details.barangay_name,
            municipality: p.details.municipality,
            province: p.details.province,
            region: p.details.region,
            address: p.details.address,
            contact: p.details.contact,
        }),
        rcd_numbering: numbering(SettingKey::RcdNumberPattern, SettingKey::RcdSerialDigits),
        dv_numbering: numbering(SettingKey::DvNumberPattern, SettingKey::DvSerialDigits),
        text_size: value(SettingKey::TextSize),
    })
}

fn security_info(connection: &Connection) -> Result<SecuritySettingsInfo, CommandError> {
    let minutes = setting_value(connection, SettingKey::AutoLockMinutes)?;
    Ok(SecuritySettingsInfo {
        auto_lock_minutes: minutes.parse().unwrap_or_default(),
        min_auto_lock_minutes: MIN_AUTO_LOCK_MINUTES,
        max_auto_lock_minutes: MAX_AUTO_LOCK_MINUTES,
        lockout_attempts: MAX_FAILED_ATTEMPTS,
        lockout_minutes: u32::try_from(LOCKOUT_MINUTES).unwrap_or_default(),
    })
}

fn fiscal_years_info(
    connection: &Connection,
    now: Moment,
) -> Result<FiscalYearsInfo, CommandError> {
    Ok(FiscalYearsInfo {
        years: list_years(connection)?
            .into_iter()
            .map(fiscal_year_info)
            .collect(),
        first_year: FIRST_FISCAL_YEAR,
        last_year: last_creatable_year(ph_date_of(now.utc)),
    })
}

fn fiscal_year_info(year: FiscalYear) -> FiscalYearInfo {
    FiscalYearInfo {
        periods: year
            .periods
            .into_iter()
            .map(|period| PeriodInfo {
                label: format!("{} {}", month_name(period.month), year.year),
                month: period.month,
                start_date: period.start_date,
                end_date: period.end_date,
                status: status_label(&period.status),
            })
            .collect(),
        year: year.year,
        start_date: year.start_date,
        end_date: year.end_date,
        status: status_label(&year.status),
    }
}

fn status_label(status: &str) -> String {
    match status {
        "open" => "Open",
        "closed" => "Closed",
        other => other,
    }
    .to_owned()
}

fn session_info(
    connection: &Connection,
    session: &Session,
    user: &User,
    entitlements: &Entitlements,
) -> Result<SessionInfo, CommandError> {
    let minutes = session.idle_timer().timeout().as_secs() / 60;
    Ok(SessionInfo {
        user: UserSummary {
            id: user.id,
            username: user.username.clone(),
            full_name: user.full_name.clone(),
            role: user.role.key().to_owned(),
            role_name: user.role.name().to_owned(),
        },
        permissions: user
            .role
            .permissions()
            .into_iter()
            .map(|permission| permission.key().to_owned())
            .collect(),
        features: entitlements
            .enabled()
            .into_iter()
            .map(|feature| FeatureSummary {
                key: feature.key().to_owned(),
                name: feature.name().to_owned(),
                switchable: feature.is_switchable(),
            })
            .collect(),
        read_only: session.is_read_only(),
        must_change_password: user.must_change_password,
        auto_lock_minutes: u32::try_from(minutes).unwrap_or(u32::MAX),
        barangay_name: barangay_name(connection)?,
        menu: menu_for(user.role, entitlements)
            .into_iter()
            .map(|page| MenuEntry {
                key: page.key().to_owned(),
                label: page.label().to_owned(),
            })
            .collect(),
        text_size: setting_value(connection, SettingKey::TextSize)?,
    })
}

/// The barangay's name from the profile, or `None` before it is set up.
fn barangay_name(connection: &Connection) -> Result<Option<String>, CommandError> {
    let name: Option<String> = connection
        .query_row(
            "SELECT barangay_name FROM barangay_profile WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(crate::error::StorageError::from)?;
    Ok(name)
}
