//! The app's Tauri commands (M1-08). Each one is a single call into
//! `treasurer_storage::commands`, where the guard checks the session, then
//! the feature, then the permission, before the service runs. No rule is
//! decided here. Every command registered in `lib.rs` must be in the
//! command table (`treasurer_storage::commands::table`); a test checks it.
//!
//! Commands that hash a password or make a backup run on a background thread (`async`), so
//! the window stays responsive during the deliberate Argon2id delay.

use std::sync::MutexGuard;

use tauri::{AppHandle, State, WebviewWindow};
use treasurer_core::auth::Moment;
use treasurer_storage::CommandContext;
use treasurer_storage::commands::{
    self as guarded, AboutInfo, AccountSeedResult, AccountsInfo, AuditLogInfo, BackupInfo,
    BackupResult, BankAccountsInfo, BankCreditDetailInfo, BankCreditFormInfo, BankCreditIdRequest,
    BankCreditPreviewInfo, BankCreditRequest, BankCreditsInfo, BookletsInfo, BudgetDetailInfo,
    BudgetFormInfo, BudgetIdRequest, BudgetInfo, BudgetRequest, CancelBankCreditRequest,
    CancelBudgetRequest, CancelDepositRequest, CancelRcdRequest, CancelReceiptRequest,
    CancelUnusedReceiptRequest, CancelVoucherRequest, CashbookFormInfo, CashbookInfo,
    CashbookRequest, ChangePasswordRequest, ChangeUserRoleRequest, CheckRegisterInfo,
    CheckRestoreRequest, ClosePreviewInfo, CommandError, CommandErrorKind, CompleteSetupRequest,
    CorrectReceiptRequest, CreateAccountRequest, CreateBackupRequest, CreateBankAccountRequest,
    CreateBookletRequest, CreateFiscalYearRequest, CreateFundRequest, CreateSupplierRequest,
    CreateUserRequest, DashboardInfo, DepositDetailInfo, DepositFormInfo, DepositIdRequest,
    DepositPreviewInfo, DepositRequest, DepositsInfo, FiscalYearsInfo, FundTemplateResult,
    FundsInfo, ListAccountsRequest, ListAuditLogRequest, ListBankCreditsRequest, ListChecksRequest,
    ListDepositsRequest, ListRcdsRequest, ListReceiptsRequest, ListSuppliersRequest,
    ListVouchersRequest, LoginRequest, MonthIdRequest, MonthsInfo, OpeningBalancesInfo,
    OpeningBalancesRequest, OpeningPreviewInfo, PostReceiptRequest, PreviewReceiptRequest,
    RcdDetailInfo, RcdFormInfo, RcdIdRequest, RcdPreviewInfo, RcdRequest, RcdsInfo,
    ReceiptFormInfo, ReceiptPreviewInfo, ReceiptsInfo, RecoveryResetRequest, RecoveryResetResponse,
    RemoveBudgetItemRequest, ReopenMonthRequest, ReplaceCheckRequest, RestoreFileInfo,
    RestorePreview, RestoreRequest, RestoreResult, SaobInfo, SaobRequest,
    SaveBarangayProfileRequest, SaveBudgetItemRequest, SaveBudgetOrdinanceRequest,
    SaveDisplayRequest, SaveNumberingRequest, SaveSecuritySettingsRequest, SaveSignatoriesRequest,
    SecuritySettingsInfo, SessionInfo, SetActiveRequest, SetContinuingRequest,
    SetFeatureEnabledRequest, SettingsInfo, SetupResponse, SuppliersInfo, UpdateAccountRequest,
    UpdateBankAccountRequest, UpdateBookletRequest, UpdateFundRequest, UpdateSupplierRequest,
    UserChangeResult, UserIdRequest, UsersInfo, VoucherDetailInfo, VoucherFormInfo,
    VoucherFormRequest, VoucherIdRequest, VoucherPreviewInfo, VoucherRequest, VouchersInfo, table,
};

use crate::database::{self, DatabaseState, DatabaseStatus};
use crate::folder_window;

fn context<'a>(
    state: &'a State<'_, DatabaseState>,
) -> Result<MutexGuard<'a, CommandContext>, CommandError> {
    state
        .context
        .lock()
        .map_err(|_| CommandError::new(CommandErrorKind::Failed))
}

/// Returns the status of opening the database, at startup or after a restore. Public: it runs before anyone logs
/// in and returns only the status, never any records.
#[tauri::command]
pub fn get_database_status(
    state: State<'_, DatabaseState>,
) -> Result<DatabaseStatus, CommandError> {
    let mut context = context(&state)?;
    let restore_offered = context.restore_allowed_without_login();
    context.run_public(&table::GET_DATABASE_STATUS, |access| {
        let mut status = state.status()?.clone();
        status.restore_offered = restore_offered;
        // If the check cannot run (for example a damaged database), setup
        // is not offered.
        status.setup_needed = access.database.is_some_and(|database| {
            treasurer_storage::setup::setup_needed(database.connection()).unwrap_or(false)
        });
        Ok(status)
    })
}

#[tauri::command(async)]
pub fn login(
    state: State<'_, DatabaseState>,
    request: LoginRequest,
) -> Result<SessionInfo, CommandError> {
    guarded::login(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command(async)]
pub fn reset_password_with_recovery_code(
    state: State<'_, DatabaseState>,
    request: RecoveryResetRequest,
) -> Result<RecoveryResetResponse, CommandError> {
    guarded::reset_password_with_recovery_code(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command(async)]
pub fn complete_first_run_setup(
    state: State<'_, DatabaseState>,
    request: CompleteSetupRequest,
) -> Result<SetupResponse, CommandError> {
    guarded::complete_first_run_setup(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_session(state: State<'_, DatabaseState>) -> Result<SessionInfo, CommandError> {
    guarded::get_session(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn logout(state: State<'_, DatabaseState>) -> Result<(), CommandError> {
    guarded::logout(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn lock(state: State<'_, DatabaseState>) -> Result<(), CommandError> {
    guarded::lock(&mut *context(&state)?, Moment::now())
}

#[tauri::command(async)]
pub fn change_password(
    state: State<'_, DatabaseState>,
    request: ChangePasswordRequest,
) -> Result<(), CommandError> {
    guarded::change_password(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn record_activity(state: State<'_, DatabaseState>) -> Result<(), CommandError> {
    guarded::record_activity(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn get_dashboard(state: State<'_, DatabaseState>) -> Result<DashboardInfo, CommandError> {
    guarded::get_dashboard(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn set_feature_enabled(
    state: State<'_, DatabaseState>,
    request: SetFeatureEnabledRequest,
) -> Result<(), CommandError> {
    guarded::set_feature_enabled(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_settings(state: State<'_, DatabaseState>) -> Result<SettingsInfo, CommandError> {
    guarded::get_settings(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn save_barangay_profile(
    state: State<'_, DatabaseState>,
    request: SaveBarangayProfileRequest,
) -> Result<SettingsInfo, CommandError> {
    guarded::save_barangay_profile(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn save_signatories(
    state: State<'_, DatabaseState>,
    request: SaveSignatoriesRequest,
) -> Result<SettingsInfo, CommandError> {
    guarded::save_signatories(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn save_numbering(
    state: State<'_, DatabaseState>,
    request: SaveNumberingRequest,
) -> Result<SettingsInfo, CommandError> {
    guarded::save_numbering(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn save_display(
    state: State<'_, DatabaseState>,
    request: SaveDisplayRequest,
) -> Result<SettingsInfo, CommandError> {
    guarded::save_display(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_security_settings(
    state: State<'_, DatabaseState>,
) -> Result<SecuritySettingsInfo, CommandError> {
    guarded::get_security_settings(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn save_security_settings(
    state: State<'_, DatabaseState>,
    request: SaveSecuritySettingsRequest,
) -> Result<SecuritySettingsInfo, CommandError> {
    guarded::save_security_settings(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_fiscal_years(state: State<'_, DatabaseState>) -> Result<FiscalYearsInfo, CommandError> {
    guarded::list_fiscal_years(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn create_fiscal_year(
    state: State<'_, DatabaseState>,
    request: CreateFiscalYearRequest,
) -> Result<FiscalYearsInfo, CommandError> {
    guarded::create_fiscal_year(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_funds(state: State<'_, DatabaseState>) -> Result<FundsInfo, CommandError> {
    guarded::list_funds(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn create_fund(
    state: State<'_, DatabaseState>,
    request: CreateFundRequest,
) -> Result<FundsInfo, CommandError> {
    guarded::create_fund(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn update_fund(
    state: State<'_, DatabaseState>,
    request: UpdateFundRequest,
) -> Result<FundsInfo, CommandError> {
    guarded::update_fund(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn set_fund_active(
    state: State<'_, DatabaseState>,
    request: SetActiveRequest,
) -> Result<FundsInfo, CommandError> {
    guarded::set_fund_active(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn load_fund_template(
    state: State<'_, DatabaseState>,
) -> Result<FundTemplateResult, CommandError> {
    guarded::load_fund_template(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn list_accounts(
    state: State<'_, DatabaseState>,
    request: ListAccountsRequest,
) -> Result<AccountsInfo, CommandError> {
    guarded::list_accounts(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn create_account(
    state: State<'_, DatabaseState>,
    request: CreateAccountRequest,
) -> Result<(), CommandError> {
    guarded::create_account(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn update_account(
    state: State<'_, DatabaseState>,
    request: UpdateAccountRequest,
) -> Result<(), CommandError> {
    guarded::update_account(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn set_account_active(
    state: State<'_, DatabaseState>,
    request: SetActiveRequest,
) -> Result<(), CommandError> {
    guarded::set_account_active(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn load_account_seed(
    state: State<'_, DatabaseState>,
) -> Result<AccountSeedResult, CommandError> {
    guarded::load_account_seed(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn list_or_booklets(state: State<'_, DatabaseState>) -> Result<BookletsInfo, CommandError> {
    guarded::list_or_booklets(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn create_or_booklet(
    state: State<'_, DatabaseState>,
    request: CreateBookletRequest,
) -> Result<BookletsInfo, CommandError> {
    guarded::create_or_booklet(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn update_or_booklet(
    state: State<'_, DatabaseState>,
    request: UpdateBookletRequest,
) -> Result<BookletsInfo, CommandError> {
    guarded::update_or_booklet(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_receipt_form(state: State<'_, DatabaseState>) -> Result<ReceiptFormInfo, CommandError> {
    guarded::get_receipt_form(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn list_receipts(
    state: State<'_, DatabaseState>,
    request: ListReceiptsRequest,
) -> Result<ReceiptsInfo, CommandError> {
    guarded::list_receipts(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn preview_receipt(
    state: State<'_, DatabaseState>,
    request: PreviewReceiptRequest,
) -> Result<ReceiptPreviewInfo, CommandError> {
    guarded::preview_receipt(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn post_receipt(
    state: State<'_, DatabaseState>,
    request: PostReceiptRequest,
) -> Result<(), CommandError> {
    guarded::post_receipt(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn cancel_receipt(
    state: State<'_, DatabaseState>,
    request: CancelReceiptRequest,
) -> Result<(), CommandError> {
    guarded::cancel_receipt(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn cancel_unused_receipt(
    state: State<'_, DatabaseState>,
    request: CancelUnusedReceiptRequest,
) -> Result<(), CommandError> {
    guarded::cancel_unused_receipt(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn correct_receipt(
    state: State<'_, DatabaseState>,
    request: CorrectReceiptRequest,
) -> Result<(), CommandError> {
    guarded::correct_receipt(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_rcd_form(state: State<'_, DatabaseState>) -> Result<RcdFormInfo, CommandError> {
    guarded::get_rcd_form(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn list_rcds(
    state: State<'_, DatabaseState>,
    request: ListRcdsRequest,
) -> Result<RcdsInfo, CommandError> {
    guarded::list_rcds(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn preview_rcd(
    state: State<'_, DatabaseState>,
    request: RcdRequest,
) -> Result<RcdPreviewInfo, CommandError> {
    guarded::preview_rcd(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_rcd(
    state: State<'_, DatabaseState>,
    request: RcdIdRequest,
) -> Result<RcdDetailInfo, CommandError> {
    guarded::get_rcd(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn post_rcd(
    state: State<'_, DatabaseState>,
    request: RcdRequest,
) -> Result<RcdDetailInfo, CommandError> {
    guarded::post_rcd(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn cancel_rcd(
    state: State<'_, DatabaseState>,
    request: CancelRcdRequest,
) -> Result<(), CommandError> {
    guarded::cancel_rcd(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_bank_accounts(
    state: State<'_, DatabaseState>,
) -> Result<BankAccountsInfo, CommandError> {
    guarded::list_bank_accounts(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn create_bank_account(
    state: State<'_, DatabaseState>,
    request: CreateBankAccountRequest,
) -> Result<BankAccountsInfo, CommandError> {
    guarded::create_bank_account(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn update_bank_account(
    state: State<'_, DatabaseState>,
    request: UpdateBankAccountRequest,
) -> Result<BankAccountsInfo, CommandError> {
    guarded::update_bank_account(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn set_bank_account_active(
    state: State<'_, DatabaseState>,
    request: SetActiveRequest,
) -> Result<BankAccountsInfo, CommandError> {
    guarded::set_bank_account_active(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_opening_balances(
    state: State<'_, DatabaseState>,
) -> Result<OpeningBalancesInfo, CommandError> {
    guarded::get_opening_balances(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn preview_opening_balances(
    state: State<'_, DatabaseState>,
    request: OpeningBalancesRequest,
) -> Result<OpeningPreviewInfo, CommandError> {
    guarded::preview_opening_balances(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn save_opening_balances(
    state: State<'_, DatabaseState>,
    request: OpeningBalancesRequest,
) -> Result<OpeningBalancesInfo, CommandError> {
    guarded::save_opening_balances(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_deposit_form(state: State<'_, DatabaseState>) -> Result<DepositFormInfo, CommandError> {
    guarded::get_deposit_form(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn list_deposits(
    state: State<'_, DatabaseState>,
    request: ListDepositsRequest,
) -> Result<DepositsInfo, CommandError> {
    guarded::list_deposits(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn preview_deposit(
    state: State<'_, DatabaseState>,
    request: DepositRequest,
) -> Result<DepositPreviewInfo, CommandError> {
    guarded::preview_deposit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_deposit(
    state: State<'_, DatabaseState>,
    request: DepositIdRequest,
) -> Result<DepositDetailInfo, CommandError> {
    guarded::get_deposit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn post_deposit(
    state: State<'_, DatabaseState>,
    request: DepositRequest,
) -> Result<DepositDetailInfo, CommandError> {
    guarded::post_deposit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn cancel_deposit(
    state: State<'_, DatabaseState>,
    request: CancelDepositRequest,
) -> Result<(), CommandError> {
    guarded::cancel_deposit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_bank_credit_form(
    state: State<'_, DatabaseState>,
) -> Result<BankCreditFormInfo, CommandError> {
    guarded::get_bank_credit_form(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn list_bank_credits(
    state: State<'_, DatabaseState>,
    request: ListBankCreditsRequest,
) -> Result<BankCreditsInfo, CommandError> {
    guarded::list_bank_credits(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn preview_bank_credit(
    state: State<'_, DatabaseState>,
    request: BankCreditRequest,
) -> Result<BankCreditPreviewInfo, CommandError> {
    guarded::preview_bank_credit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_bank_credit(
    state: State<'_, DatabaseState>,
    request: BankCreditIdRequest,
) -> Result<BankCreditDetailInfo, CommandError> {
    guarded::get_bank_credit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn post_bank_credit(
    state: State<'_, DatabaseState>,
    request: BankCreditRequest,
) -> Result<BankCreditDetailInfo, CommandError> {
    guarded::post_bank_credit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn cancel_bank_credit(
    state: State<'_, DatabaseState>,
    request: CancelBankCreditRequest,
) -> Result<(), CommandError> {
    guarded::cancel_bank_credit(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_cashbook_form(
    state: State<'_, DatabaseState>,
) -> Result<CashbookFormInfo, CommandError> {
    guarded::get_cashbook_form(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn get_cashbook(
    state: State<'_, DatabaseState>,
    request: CashbookRequest,
) -> Result<CashbookInfo, CommandError> {
    guarded::get_cashbook(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_months(state: State<'_, DatabaseState>) -> Result<MonthsInfo, CommandError> {
    guarded::list_months(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn preview_close_month(
    state: State<'_, DatabaseState>,
    request: MonthIdRequest,
) -> Result<ClosePreviewInfo, CommandError> {
    guarded::preview_close_month(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn close_month(
    state: State<'_, DatabaseState>,
    request: MonthIdRequest,
) -> Result<MonthsInfo, CommandError> {
    guarded::close_month(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn reopen_month(
    state: State<'_, DatabaseState>,
    request: ReopenMonthRequest,
) -> Result<MonthsInfo, CommandError> {
    guarded::reopen_month(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_budget_form(state: State<'_, DatabaseState>) -> Result<BudgetFormInfo, CommandError> {
    guarded::get_budget_form(&mut *context(&state)?, Moment::now())
}

#[tauri::command]
pub fn get_budget(
    state: State<'_, DatabaseState>,
    request: BudgetRequest,
) -> Result<BudgetInfo, CommandError> {
    guarded::get_budget(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_saob(
    state: State<'_, DatabaseState>,
    request: SaobRequest,
) -> Result<SaobInfo, CommandError> {
    guarded::get_saob(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_budget_entry(
    state: State<'_, DatabaseState>,
    request: BudgetIdRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::get_budget_entry(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn start_annual_budget(
    state: State<'_, DatabaseState>,
    request: BudgetRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::start_annual_budget(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn start_supplemental_budget(
    state: State<'_, DatabaseState>,
    request: BudgetRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::start_supplemental_budget(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn set_budget_item_continuing(
    state: State<'_, DatabaseState>,
    request: SetContinuingRequest,
) -> Result<(), CommandError> {
    guarded::set_budget_item_continuing(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn copy_cancelled_budget(
    state: State<'_, DatabaseState>,
    request: BudgetIdRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::copy_cancelled_budget(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn save_budget_ordinance(
    state: State<'_, DatabaseState>,
    request: SaveBudgetOrdinanceRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::save_budget_ordinance(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn save_budget_item(
    state: State<'_, DatabaseState>,
    request: SaveBudgetItemRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::save_budget_item(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn remove_budget_item(
    state: State<'_, DatabaseState>,
    request: RemoveBudgetItemRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::remove_budget_item(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn discard_budget_draft(
    state: State<'_, DatabaseState>,
    request: BudgetIdRequest,
) -> Result<(), CommandError> {
    guarded::discard_budget_draft(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn preview_budget(
    state: State<'_, DatabaseState>,
    request: BudgetIdRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::preview_budget(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn post_budget(
    state: State<'_, DatabaseState>,
    request: BudgetIdRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::post_budget(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn cancel_budget(
    state: State<'_, DatabaseState>,
    request: CancelBudgetRequest,
) -> Result<BudgetDetailInfo, CommandError> {
    guarded::cancel_budget(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_suppliers(
    state: State<'_, DatabaseState>,
    request: ListSuppliersRequest,
) -> Result<SuppliersInfo, CommandError> {
    guarded::list_suppliers(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn create_supplier(
    state: State<'_, DatabaseState>,
    request: CreateSupplierRequest,
) -> Result<(), CommandError> {
    guarded::create_supplier(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn update_supplier(
    state: State<'_, DatabaseState>,
    request: UpdateSupplierRequest,
) -> Result<(), CommandError> {
    guarded::update_supplier(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn set_supplier_active(
    state: State<'_, DatabaseState>,
    request: SetActiveRequest,
) -> Result<(), CommandError> {
    guarded::set_supplier_active(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_voucher_form(
    state: State<'_, DatabaseState>,
    request: VoucherFormRequest,
) -> Result<VoucherFormInfo, CommandError> {
    guarded::get_voucher_form(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_vouchers(
    state: State<'_, DatabaseState>,
    request: ListVouchersRequest,
) -> Result<VouchersInfo, CommandError> {
    guarded::list_vouchers(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn preview_voucher(
    state: State<'_, DatabaseState>,
    request: VoucherRequest,
) -> Result<VoucherPreviewInfo, CommandError> {
    guarded::preview_voucher(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_voucher(
    state: State<'_, DatabaseState>,
    request: VoucherIdRequest,
) -> Result<VoucherDetailInfo, CommandError> {
    guarded::get_voucher(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn post_voucher(
    state: State<'_, DatabaseState>,
    request: VoucherRequest,
) -> Result<VoucherDetailInfo, CommandError> {
    guarded::post_voucher(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn cancel_voucher(
    state: State<'_, DatabaseState>,
    request: CancelVoucherRequest,
) -> Result<VoucherDetailInfo, CommandError> {
    guarded::cancel_voucher(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_checks(
    state: State<'_, DatabaseState>,
    request: ListChecksRequest,
) -> Result<CheckRegisterInfo, CommandError> {
    guarded::list_checks(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn replace_check(
    state: State<'_, DatabaseState>,
    request: ReplaceCheckRequest,
) -> Result<VoucherDetailInfo, CommandError> {
    guarded::replace_check(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_users(state: State<'_, DatabaseState>) -> Result<UsersInfo, CommandError> {
    guarded::list_users(&mut *context(&state)?, Moment::now())
}

#[tauri::command(async)]
pub fn create_user(
    state: State<'_, DatabaseState>,
    request: CreateUserRequest,
) -> Result<UserChangeResult, CommandError> {
    guarded::create_user(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command(async)]
pub fn change_user_role(
    state: State<'_, DatabaseState>,
    request: ChangeUserRoleRequest,
) -> Result<UserChangeResult, CommandError> {
    guarded::change_user_role(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command(async)]
pub fn reset_user_password(
    state: State<'_, DatabaseState>,
    request: UserIdRequest,
) -> Result<UserChangeResult, CommandError> {
    guarded::reset_user_password(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn deactivate_user(
    state: State<'_, DatabaseState>,
    request: UserIdRequest,
) -> Result<UsersInfo, CommandError> {
    guarded::deactivate_user(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn list_audit_log(
    state: State<'_, DatabaseState>,
    request: ListAuditLogRequest,
) -> Result<AuditLogInfo, CommandError> {
    guarded::list_audit_log(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command]
pub fn get_backup_info(state: State<'_, DatabaseState>) -> Result<BackupInfo, CommandError> {
    guarded::get_backup_info(&mut *context(&state)?, Moment::now())
}

/// Checks that the user may back up, opens the folder window, and keeps the
/// answer. The database is not held while the window is open.
#[tauri::command(async)]
pub fn choose_backup_folder(
    window: WebviewWindow,
    state: State<'_, DatabaseState>,
) -> Result<BackupInfo, CommandError> {
    guarded::choose_backup_folder(&mut *context(&state)?, None, Moment::now())?;
    let picked = folder_window::pick_backup_folder(&window);
    guarded::choose_backup_folder(&mut *context(&state)?, picked, Moment::now())
}

#[tauri::command(async)]
pub fn create_backup(
    state: State<'_, DatabaseState>,
    request: CreateBackupRequest,
) -> Result<BackupResult, CommandError> {
    guarded::create_backup(&mut *context(&state)?, request, Moment::now())
}

/// Checks that the user may restore, opens the file window, and keeps the
/// answer. The database is not held while the window is open.
#[tauri::command(async)]
pub fn choose_restore_file(
    window: WebviewWindow,
    state: State<'_, DatabaseState>,
) -> Result<RestoreFileInfo, CommandError> {
    guarded::choose_restore_file(&mut *context(&state)?, None, Moment::now())?;
    let picked = folder_window::pick_backup_file(&window);
    guarded::choose_restore_file(&mut *context(&state)?, picked, Moment::now())
}

#[tauri::command(async)]
pub fn check_restore_file(
    state: State<'_, DatabaseState>,
    request: CheckRestoreRequest,
) -> Result<RestorePreview, CommandError> {
    guarded::check_restore_file(&mut *context(&state)?, request, Moment::now())
}

#[tauri::command(async)]
pub fn restore_backup(
    app: AppHandle,
    state: State<'_, DatabaseState>,
    request: RestoreRequest,
) -> Result<RestoreResult, CommandError> {
    let reopen = || database::reopen(&app, &state);
    guarded::restore_backup(&mut *context(&state)?, request, reopen, Moment::now())
}

/// As `choose_restore_file`, before anyone can log in.
#[tauri::command(async)]
pub fn choose_recovery_file(
    window: WebviewWindow,
    state: State<'_, DatabaseState>,
) -> Result<RestoreFileInfo, CommandError> {
    guarded::choose_recovery_file(&mut *context(&state)?, None)?;
    let picked = folder_window::pick_backup_file(&window);
    guarded::choose_recovery_file(&mut *context(&state)?, picked)
}

#[tauri::command(async)]
pub fn check_recovery_file(
    state: State<'_, DatabaseState>,
    request: CheckRestoreRequest,
) -> Result<RestorePreview, CommandError> {
    guarded::check_recovery_file(&mut *context(&state)?, request)
}

#[tauri::command(async)]
pub fn restore_recovery_file(
    app: AppHandle,
    state: State<'_, DatabaseState>,
    request: RestoreRequest,
) -> Result<RestoreResult, CommandError> {
    let reopen = || database::reopen(&app, &state);
    guarded::restore_recovery_file(&mut *context(&state)?, request, reopen)
}

#[tauri::command]
pub fn get_about(state: State<'_, DatabaseState>) -> Result<AboutInfo, CommandError> {
    guarded::get_about(&mut *context(&state)?, Moment::now())
}
