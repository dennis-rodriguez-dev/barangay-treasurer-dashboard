import { invoke } from '@tauri-apps/api/core';
import type {
  AboutInfo,
  AccountSeedResult,
  AccountsInfo,
  AuditLogInfo,
  BackupInfo,
  BackupResult,
  CheckRestoreRequest,
  RestoreFileInfo,
  RestorePreview,
  RestoreRequest,
  RestoreResult,
  BankAccountsInfo,
  BankCreditDetailInfo,
  BankCreditFormInfo,
  BankCreditIdRequest,
  BankCreditPreviewInfo,
  BankCreditRequest,
  BankCreditsInfo,
  BookletsInfo,
  CancelBankCreditRequest,
  CancelDepositRequest,
  CancelRcdRequest,
  CancelReceiptRequest,
  CancelUnusedReceiptRequest,
  BudgetDetailInfo,
  BudgetFormInfo,
  BudgetIdRequest,
  BudgetInfo,
  BudgetRequest,
  CancelBudgetRequest,
  RemoveBudgetItemRequest,
  SaobInfo,
  SaobRequest,
  SaveBudgetItemRequest,
  SetContinuingRequest,
  SaveBudgetOrdinanceRequest,
  CashbookFormInfo,
  CashbookInfo,
  CashbookRequest,
  ClosePreviewInfo,
  MonthIdRequest,
  MonthsInfo,
  ReopenMonthRequest,
  ChangePasswordRequest,
  ChangeUserRoleRequest,
  CommandError,
  CompleteSetupRequest,
  CorrectReceiptRequest,
  CreateAccountRequest,
  CreateBackupRequest,
  CreateBankAccountRequest,
  CreateBookletRequest,
  CreateFiscalYearRequest,
  CreateFundRequest,
  CreateSupplierRequest,
  CreateUserRequest,
  DashboardInfo,
  DepositDetailInfo,
  DepositFormInfo,
  DepositIdRequest,
  DepositPreviewInfo,
  DepositRequest,
  DepositsInfo,
  FiscalYearsInfo,
  FundsInfo,
  FundTemplateResult,
  ListAccountsRequest,
  ListAuditLogRequest,
  ListBankCreditsRequest,
  ListDepositsRequest,
  ListRcdsRequest,
  ListSuppliersRequest,
  ListReceiptsRequest,
  LoginRequest,
  OpeningBalancesInfo,
  OpeningBalancesRequest,
  OpeningPreviewInfo,
  PostReceiptRequest,
  PreviewReceiptRequest,
  RcdDetailInfo,
  RcdFormInfo,
  RcdIdRequest,
  RcdPreviewInfo,
  RcdRequest,
  RcdsInfo,
  ReceiptFormInfo,
  ReceiptPreviewInfo,
  ReceiptsInfo,
  RecoveryResetRequest,
  RecoveryResetResponse,
  SaveBarangayProfileRequest,
  SaveDisplayRequest,
  SaveNumberingRequest,
  SaveSecuritySettingsRequest,
  SaveSignatoriesRequest,
  SecuritySettingsInfo,
  SessionInfo,
  SetActiveRequest,
  SetFeatureEnabledRequest,
  SettingsInfo,
  SetupResponse,
  SuppliersInfo,
  UpdateAccountRequest,
  UpdateBankAccountRequest,
  UpdateBookletRequest,
  UpdateFundRequest,
  UpdateSupplierRequest,
  CancelVoucherRequest,
  CheckRegisterInfo,
  ListChecksRequest,
  ListVouchersRequest,
  ReplaceCheckRequest,
  VoucherDetailInfo,
  VoucherFormInfo,
  VoucherFormRequest,
  VoucherIdRequest,
  VoucherPreviewInfo,
  VoucherRequest,
  VouchersInfo,
  UserChangeResult,
  UserIdRequest,
  UsersInfo,
} from './generated/commands';

export type * from './generated/commands';

/**
 * Typed calls to the app's commands. Every command is checked in Rust (session, then feature,
 * then permission), so these wrappers decide nothing; a refusal rejects with a `CommandError`.
 */

/** True if `error` is a refusal or failure returned by a command. */
export function isCommandError(error: unknown): error is CommandError {
  return (
    typeof error === 'object' &&
    error !== null &&
    'kind' in error &&
    'message' in error &&
    typeof (error as CommandError).message === 'string'
  );
}

/** Logs in. Any open session is replaced. */
export function login(request: LoginRequest): Promise<SessionInfo> {
  return invoke<SessionInfo>('login', { request });
}

/**
 * First-run setup: saves the barangay profile and creates the first Administrator, then signs
 * them in. Refused in Rust once any Administrator exists. Returns the recovery code to print.
 */
export function completeFirstRunSetup(request: CompleteSetupRequest): Promise<SetupResponse> {
  return invoke<SetupResponse>('complete_first_run_setup', { request });
}

/** Sets a new Administrator password with the recovery code; returns the new code to print. */
export function resetPasswordWithRecoveryCode(
  request: RecoveryResetRequest,
): Promise<RecoveryResetResponse> {
  return invoke<RecoveryResetResponse>('reset_password_with_recovery_code', { request });
}

/** The signed-in session. Reading it does not postpone the auto-lock. */
export function getSession(): Promise<SessionInfo> {
  return invoke<SessionInfo>('get_session');
}

/** Logs out. */
export function logout(): Promise<void> {
  return invoke<void>('logout');
}

/** Locks the screen. Unlocking is a new login. */
export function lock(): Promise<void> {
  return invoke<void>('lock');
}

/** Changes the signed-in user's own password. */
export function changePassword(request: ChangePasswordRequest): Promise<void> {
  return invoke<void>('change_password', { request });
}

/**
 * Records real keyboard or mouse input, postponing the auto-lock. Call it only from user input,
 * at most once a minute, never from a timer (decision 0008).
 */
export function recordActivity(): Promise<void> {
  return invoke<void>('record_activity');
}

/**
 * The dashboard: today's date (Philippine time) and the widgets this user sees, decided in Rust.
 * Reading it does not postpone the auto-lock.
 */
export function getDashboard(): Promise<DashboardInfo> {
  return invoke<DashboardInfo>('get_dashboard');
}

/** Turns an optional feature on or off (Administrator, `settings.manage`). */
export function setFeatureEnabled(request: SetFeatureEnabledRequest): Promise<void> {
  return invoke<void>('set_feature_enabled', { request });
}

/**
 * The Barangay profile, Signatories, Numbering and Display tabs (Administrator,
 * `settings.manage`). Reading them does not postpone the auto-lock.
 */
export function getSettings(): Promise<SettingsInfo> {
  return invoke<SettingsInfo>('get_settings');
}

/** Saves the barangay's name and location; the first save creates the profile. */
export function saveBarangayProfile(request: SaveBarangayProfileRequest): Promise<SettingsInfo> {
  return invoke<SettingsInfo>('save_barangay_profile', { request });
}

/** Saves the two signatories. The barangay profile must be saved first. */
export function saveSignatories(request: SaveSignatoriesRequest): Promise<SettingsInfo> {
  return invoke<SettingsInfo>('save_signatories', { request });
}

/** Saves the provisional RCD and DV number patterns. Rust checks them and returns the preview. */
export function saveNumbering(request: SaveNumberingRequest): Promise<SettingsInfo> {
  return invoke<SettingsInfo>('save_numbering', { request });
}

/** Saves the text size. */
export function saveDisplay(request: SaveDisplayRequest): Promise<SettingsInfo> {
  return invoke<SettingsInfo>('save_display', { request });
}

/** The Security tab: the auto-lock time and the fixed lockout rule. */
export function getSecuritySettings(): Promise<SecuritySettingsInfo> {
  return invoke<SecuritySettingsInfo>('get_security_settings');
}

/** Saves the auto-lock time. It applies from the next sign-in. */
export function saveSecuritySettings(
  request: SaveSecuritySettingsRequest,
): Promise<SecuritySettingsInfo> {
  return invoke<SecuritySettingsInfo>('save_security_settings', { request });
}

/**
 * Every fiscal year with its periods, and the years that can be created (Treasurer,
 * `fiscal_years.manage`). Reading them does not postpone the auto-lock.
 */
export function listFiscalYears(): Promise<FiscalYearsInfo> {
  return invoke<FiscalYearsInfo>('list_fiscal_years');
}

/** Creates a fiscal year with its 12 open monthly periods. */
export function createFiscalYear(request: CreateFiscalYearRequest): Promise<FiscalYearsInfo> {
  return invoke<FiscalYearsInfo>('create_fiscal_year', { request });
}

/**
 * Every fund, formatted by Rust (Treasurer, `funds.manage`). Reading them does not postpone the
 * auto-lock.
 */
export function listFunds(): Promise<FundsInfo> {
  return invoke<FundsInfo>('list_funds');
}

/** Adds a fund. Rust checks the code, name and percentage. */
export function createFund(request: CreateFundRequest): Promise<FundsInfo> {
  return invoke<FundsInfo>('create_fund', { request });
}

/** Saves a fund. Its code can change only while no record uses it. */
export function updateFund(request: UpdateFundRequest): Promise<FundsInfo> {
  return invoke<FundsInfo>('update_fund', { request });
}

/** Deactivates or reactivates a fund. Funds are never deleted. */
export function setFundActive(request: SetActiveRequest): Promise<FundsInfo> {
  return invoke<FundsInfo>('set_fund_active', { request });
}

/** Adds the standard template funds that are missing; existing funds are never changed. */
export function loadFundTemplate(): Promise<FundTemplateResult> {
  return invoke<FundTemplateResult>('load_fund_template');
}

/**
 * The accounts whose code or title contains the query, and how many exist (Treasurer,
 * `accounts.manage`). Reading them does not postpone the auto-lock.
 */
export function listAccounts(request: ListAccountsRequest): Promise<AccountsInfo> {
  return invoke<AccountsInfo>('list_accounts', { request });
}

/** Adds an account. Rust checks the code, title and class. */
export function createAccount(request: CreateAccountRequest): Promise<void> {
  return invoke<void>('create_account', { request });
}

/** Saves an account. Its code and class can change only while no record uses it. */
export function updateAccount(request: UpdateAccountRequest): Promise<void> {
  return invoke<void>('update_account', { request });
}

/** Deactivates or reactivates an account. Accounts are never deleted. */
export function setAccountActive(request: SetActiveRequest): Promise<void> {
  return invoke<void>('set_account_active', { request });
}

/** Adds the accounts of the provisional standard list that are missing. */
export function loadAccountSeed(): Promise<AccountSeedResult> {
  return invoke<AccountSeedResult>('load_account_seed');
}

/**
 * Every official receipt booklet with its next and missing numbers (Treasurer,
 * `collections.post`). Reading them does not postpone the auto-lock.
 */
export function listOrBooklets(): Promise<BookletsInfo> {
  return invoke<BookletsInfo>('list_or_booklets');
}

/** Registers a booklet. Rust refuses a range that overlaps another one. */
export function createOrBooklet(request: CreateBookletRequest): Promise<BookletsInfo> {
  return invoke<BookletsInfo>('create_or_booklet', { request });
}

/** Saves a booklet. Refused once a receipt was recorded from it. */
export function updateOrBooklet(request: UpdateBookletRequest): Promise<BookletsInfo> {
  return invoke<BookletsInfo>('update_or_booklet', { request });
}

/** What the receipt form offers, or what to set up first. */
export function getReceiptForm(): Promise<ReceiptFormInfo> {
  return invoke<ReceiptFormInfo>('get_receipt_form');
}

/** How many receipts wait to be reported, and the dates the next RCD can end on. */
export function getRcdForm(): Promise<RcdFormInfo> {
  return invoke<RcdFormInfo>('get_rcd_form');
}

/** One page of RCDs, newest first. */
export function listRcds(request: ListRcdsRequest): Promise<RcdsInfo> {
  return invoke<RcdsInfo>('list_rcds', { request });
}

/** Works out the RCD up to a date, and what blocks it. Saves nothing. */
export function previewRcd(request: RcdRequest): Promise<RcdPreviewInfo> {
  return invoke<RcdPreviewInfo>('preview_rcd', { request });
}

/** One RCD exactly as it was posted. */
export function getRcd(request: RcdIdRequest): Promise<RcdDetailInfo> {
  return invoke<RcdDetailInfo>('get_rcd', { request });
}

/** Posts an RCD and returns it with its number. It can't be edited or deleted afterwards. */
export function postRcd(request: RcdRequest): Promise<RcdDetailInfo> {
  return invoke<RcdDetailInfo>('post_rcd', { request });
}

/** Cancels the newest posted RCD (`transactions.cancel`). Its number stays used. */
export function cancelRcd(request: CancelRcdRequest): Promise<void> {
  return invoke<void>('cancel_rcd', { request });
}

/** The bank accounts. */
export function listBankAccounts(): Promise<BankAccountsInfo> {
  return invoke<BankAccountsInfo>('list_bank_accounts');
}

/** Add a bank account. */
export function createBankAccount(request: CreateBankAccountRequest): Promise<BankAccountsInfo> {
  return invoke<BankAccountsInfo>('create_bank_account', { request });
}

/** Edit a bank account. A used one's bank and number are fixed. */
export function updateBankAccount(request: UpdateBankAccountRequest): Promise<BankAccountsInfo> {
  return invoke<BankAccountsInfo>('update_bank_account', { request });
}

/** Deactivate or reactivate a bank account. There is no delete. */
export function setBankAccountActive(request: SetActiveRequest): Promise<BankAccountsInfo> {
  return invoke<BankAccountsInfo>('set_bank_account_active', { request });
}

/** The opening balances and what the form offers. */
export function getOpeningBalances(): Promise<OpeningBalancesInfo> {
  return invoke<OpeningBalancesInfo>('get_opening_balances');
}

/** Check opening balances, without saving them. */
export function previewOpeningBalances(
  request: OpeningBalancesRequest,
): Promise<OpeningPreviewInfo> {
  return invoke<OpeningPreviewInfo>('preview_opening_balances', { request });
}

/** Save or correct the opening balances. */
export function saveOpeningBalances(request: OpeningBalancesRequest): Promise<OpeningBalancesInfo> {
  return invoke<OpeningBalancesInfo>('save_opening_balances', { request });
}

/** What is undeposited and where it can go. */
export function getDepositForm(): Promise<DepositFormInfo> {
  return invoke<DepositFormInfo>('get_deposit_form');
}

/** One page of deposits. */
export function listDeposits(request: ListDepositsRequest): Promise<DepositsInfo> {
  return invoke<DepositsInfo>('list_deposits', { request });
}

/** Check a deposit and work out its amount, without saving it. */
export function previewDeposit(request: DepositRequest): Promise<DepositPreviewInfo> {
  return invoke<DepositPreviewInfo>('preview_deposit', { request });
}

/** One deposit and what it covers. */
export function getDeposit(request: DepositIdRequest): Promise<DepositDetailInfo> {
  return invoke<DepositDetailInfo>('get_deposit', { request });
}

/** Post a deposit. It is final: there is no edit and no delete. */
export function postDeposit(request: DepositRequest): Promise<DepositDetailInfo> {
  return invoke<DepositDetailInfo>('post_deposit', { request });
}

/** Cancel a posted deposit. */
export function cancelDeposit(request: CancelDepositRequest): Promise<void> {
  return invoke<void>('cancel_deposit', { request });
}

/** The accounts and funds the bank credit form offers. */
export function getBankCreditForm(): Promise<BankCreditFormInfo> {
  return invoke<BankCreditFormInfo>('get_bank_credit_form');
}

/** One page of bank credits. */
export function listBankCredits(request: ListBankCreditsRequest): Promise<BankCreditsInfo> {
  return invoke<BankCreditsInfo>('list_bank_credits', { request });
}

/** Check a bank credit and add it up, without saving it. */
export function previewBankCredit(request: BankCreditRequest): Promise<BankCreditPreviewInfo> {
  return invoke<BankCreditPreviewInfo>('preview_bank_credit', { request });
}

/** One bank credit and what it is for. */
export function getBankCredit(request: BankCreditIdRequest): Promise<BankCreditDetailInfo> {
  return invoke<BankCreditDetailInfo>('get_bank_credit', { request });
}

/** Post a bank credit. It is final: there is no edit and no delete. */
export function postBankCredit(request: BankCreditRequest): Promise<BankCreditDetailInfo> {
  return invoke<BankCreditDetailInfo>('post_bank_credit', { request });
}

/** Cancel a posted bank credit. */
export function cancelBankCredit(request: CancelBankCreditRequest): Promise<void> {
  return invoke<void>('cancel_bank_credit', { request });
}

/** The months and bank accounts that have a cashbook. */
export function getCashbookForm(): Promise<CashbookFormInfo> {
  return invoke<CashbookFormInfo>('get_cashbook_form');
}

/** One month of cash in treasury or of a bank account, computed from posted records. */
export function getCashbook(request: CashbookRequest): Promise<CashbookInfo> {
  return invoke<CashbookInfo>('get_cashbook', { request });
}

/** The months, and which are closed. */
export function listMonths(): Promise<MonthsInfo> {
  return invoke<MonthsInfo>('list_months');
}

/** What closing a month would save, and what stops it. Saves nothing. */
export function previewCloseMonth(request: MonthIdRequest): Promise<ClosePreviewInfo> {
  return invoke<ClosePreviewInfo>('preview_close_month', { request });
}

/** Close the next month. Only the Treasurer can. */
export function closeMonth(request: MonthIdRequest): Promise<MonthsInfo> {
  return invoke<MonthsInfo>('close_month', { request });
}

/** Reopen the newest closed month, with a reason. Only the Administrator can. */
export function reopenMonth(request: ReopenMonthRequest): Promise<MonthsInfo> {
  return invoke<MonthsInfo>('reopen_month', { request });
}

/** One page of official receipts, newest first. Reading it does not postpone the auto-lock. */
export function listReceipts(request: ListReceiptsRequest): Promise<ReceiptsInfo> {
  return invoke<ReceiptsInfo>('list_receipts', { request });
}

/** Checks a receipt and returns its total and any skipped numbers. Saves nothing. */
export function previewReceipt(request: PreviewReceiptRequest): Promise<ReceiptPreviewInfo> {
  return invoke<ReceiptPreviewInfo>('preview_receipt', { request });
}

/** Records a receipt. It can't be edited or deleted afterwards. */
export function postReceipt(request: PostReceiptRequest): Promise<void> {
  return invoke<void>('post_receipt', { request });
}

/** Cancels a recorded receipt (`transactions.cancel`). Its number stays used. */
export function cancelReceipt(request: CancelReceiptRequest): Promise<void> {
  return invoke<void>('cancel_receipt', { request });
}

/** Records a spoiled form that nothing was collected with (`transactions.cancel`). */
export function cancelUnusedReceipt(request: CancelUnusedReceiptRequest): Promise<void> {
  return invoke<void>('cancel_unused_receipt', { request });
}

/** Replaces a wrongly typed entry (`transactions.cancel`). Both entries are kept. */
export function correctReceipt(request: CorrectReceiptRequest): Promise<void> {
  return invoke<void>('correct_receipt', { request });
}

/** What the Budget page offers. Whoever sees reports reads budgets; only `budget.manage` changes them. */
export function getBudgetForm(): Promise<BudgetFormInfo> {
  return invoke<BudgetFormInfo>('get_budget_form');
}

/** What is appropriated in a fiscal year. */
export function getBudget(request: BudgetRequest): Promise<BudgetInfo> {
  return invoke<BudgetInfo>('get_budget', { request });
}

/** The Statement of Appropriations, Obligations and Balances up to the end of a month. */
export function getSaob(request: SaobRequest): Promise<SaobInfo> {
  return invoke<SaobInfo>('get_saob', { request });
}

/** One budget with its items. */
export function getBudgetEntry(request: BudgetIdRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('get_budget_entry', { request });
}

/** Starts the draft of a year's annual budget. */
export function startAnnualBudget(request: BudgetRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('start_annual_budget', { request });
}

/** Starts the draft of a supplemental budget. */
export function startSupplementalBudget(request: BudgetRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('start_supplemental_budget', { request });
}

/** Marks a posted item as continuing, or takes the mark away. */
export function setBudgetItemContinuing(request: SetContinuingRequest): Promise<void> {
  return invoke<void>('set_budget_item_continuing', { request });
}

/** Starts a draft with the items of a cancelled budget. */
export function copyCancelledBudget(request: BudgetIdRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('copy_cancelled_budget', { request });
}

/** Saves a draft's ordinance number and date. */
export function saveBudgetOrdinance(
  request: SaveBudgetOrdinanceRequest,
): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('save_budget_ordinance', { request });
}

/** Adds an item to a draft, or replaces one. */
export function saveBudgetItem(request: SaveBudgetItemRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('save_budget_item', { request });
}

/** Takes an item out of a draft. */
export function removeBudgetItem(request: RemoveBudgetItemRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('remove_budget_item', { request });
}

/** Removes a draft. Only a draft can be removed. */
export function discardBudgetDraft(request: BudgetIdRequest): Promise<void> {
  return invoke<void>('discard_budget_draft', { request });
}

/** Checks that a draft can be posted and adds it up. Saves nothing. */
export function previewBudget(request: BudgetIdRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('preview_budget', { request });
}

/** Posts a draft. */
export function postBudget(request: BudgetIdRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('post_budget', { request });
}

/** Cancels a posted budget, with a reason. */
export function cancelBudget(request: CancelBudgetRequest): Promise<BudgetDetailInfo> {
  return invoke<BudgetDetailInfo>('cancel_budget', { request });
}

/** The bank accounts, suppliers and budget items for a voucher of a date (Treasurer). */
export function getVoucherForm(request: VoucherFormRequest): Promise<VoucherFormInfo> {
  return invoke<VoucherFormInfo>('get_voucher_form', { request });
}

/** One page of the vouchers that match a search, newest first (`reports.view`). */
export function listVouchers(request: ListVouchersRequest): Promise<VouchersInfo> {
  return invoke<VouchersInfo>('list_vouchers', { request });
}

/** Checks a voucher and adds it up. Saves nothing. */
export function previewVoucher(request: VoucherRequest): Promise<VoucherPreviewInfo> {
  return invoke<VoucherPreviewInfo>('preview_voucher', { request });
}

/** One voucher, what it is charged to and its checks (`reports.view`). */
export function getVoucher(request: VoucherIdRequest): Promise<VoucherDetailInfo> {
  return invoke<VoucherDetailInfo>('get_voucher', { request });
}

/** Posts a voucher with its check. It is final. */
export function postVoucher(request: VoucherRequest): Promise<VoucherDetailInfo> {
  return invoke<VoucherDetailInfo>('post_voucher', { request });
}

/** Cancels a posted voucher and its check. The budget is free again. */
export function cancelVoucher(request: CancelVoucherRequest): Promise<VoucherDetailInfo> {
  return invoke<VoucherDetailInfo>('cancel_voucher', { request });
}

/** The check register, with its totals (`reports.view`). */
export function listChecks(request: ListChecksRequest): Promise<CheckRegisterInfo> {
  return invoke<CheckRegisterInfo>('list_checks', { request });
}

/** Replaces the spoiled check of a voucher (Treasurer, `checks.post`). */
export function replaceCheck(request: ReplaceCheckRequest): Promise<VoucherDetailInfo> {
  return invoke<VoucherDetailInfo>('replace_check', { request });
}

/**
 * The suppliers whose name or TIN contains the query, and how many exist (Treasurer,
 * `suppliers.manage`). Reading them does not postpone the auto-lock.
 */
export function listSuppliers(request: ListSuppliersRequest): Promise<SuppliersInfo> {
  return invoke<SuppliersInfo>('list_suppliers', { request });
}

/** Adds a supplier. Rust checks every field. */
export function createSupplier(request: CreateSupplierRequest): Promise<void> {
  return invoke<void>('create_supplier', { request });
}

/** Saves a supplier. Vouchers already posted keep their own copy. */
export function updateSupplier(request: UpdateSupplierRequest): Promise<void> {
  return invoke<void>('update_supplier', { request });
}

/** Deactivates or reactivates a supplier. There is no delete. */
export function setSupplierActive(request: SetActiveRequest): Promise<void> {
  return invoke<void>('set_supplier_active', { request });
}

/**
 * Every account, with what the Administrator may do to each (Administrator, `users.manage`).
 * Reading them does not postpone the auto-lock.
 */
export function listUsers(): Promise<UsersInfo> {
  return invoke<UsersInfo>('list_users');
}

/**
 * Adds an Administrator or Treasurer account. Rust makes the temporary password, returned once
 * to hand over, and a recovery code for a new Administrator.
 */
export function createUser(request: CreateUserRequest): Promise<UserChangeResult> {
  return invoke<UserChangeResult>('create_user', { request });
}

/** Gives an account the Administrator or Treasurer role. */
export function changeUserRole(request: ChangeUserRoleRequest): Promise<UserChangeResult> {
  return invoke<UserChangeResult>('change_user_role', { request });
}

/** Resets a forgotten password to a temporary one, returned once. Changes no financial record. */
export function resetUserPassword(request: UserIdRequest): Promise<UserChangeResult> {
  return invoke<UserChangeResult>('reset_user_password', { request });
}

/** Deactivates an account and ends its session. Accounts are never deleted. */
export function deactivateUser(request: UserIdRequest): Promise<UsersInfo> {
  return invoke<UsersInfo>('deactivate_user', { request });
}

/**
 * One page of the audit log, newest first (Administrator and Treasurer, `audit.view`). Read-only;
 * reading it does not postpone the auto-lock.
 */
export function listAuditLog(request: ListAuditLogRequest): Promise<AuditLogInfo> {
  return invoke<AuditLogInfo>('list_audit_log', { request });
}

/**
 * The last backup's date and the chosen folder (Administrator and Treasurer, `backup.create`).
 * Reading them does not postpone the auto-lock.
 */
export function getBackupInfo(): Promise<BackupInfo> {
  return invoke<BackupInfo>('get_backup_info');
}

/**
 * Opens the Windows folder window. Rust keeps the folder picked; the UI only shows its name.
 * Cancelling keeps the folder chosen before.
 */
export function chooseBackupFolder(): Promise<BackupInfo> {
  return invoke<BackupInfo>('choose_backup_folder');
}

/** Saves an encrypted backup in the chosen folder. Never replaces an existing file. */
export function createBackup(request: CreateBackupRequest): Promise<BackupResult> {
  return invoke<BackupResult>('create_backup', { request });
}

/**
 * The three steps of a restore (decision 0019). `signedIn` is for an Administrator
 * (`backup.restore`). `recovery` needs no login, and Rust refuses it unless no Administrator
 * exists yet, or the database is missing or cannot be unlocked.
 */
export type RestoreWay = 'signedIn' | 'recovery';

/** Opens the Windows file window. Rust keeps the file picked; the UI only shows its name. */
export function chooseRestoreFile(way: RestoreWay): Promise<RestoreFileInfo> {
  return invoke<RestoreFileInfo>(
    way === 'signedIn' ? 'choose_restore_file' : 'choose_recovery_file',
  );
}

/** Checks the picked backup and its password, and says what it holds. Replaces nothing. */
export function checkRestoreFile(
  way: RestoreWay,
  request: CheckRestoreRequest,
): Promise<RestorePreview> {
  return invoke<RestorePreview>(way === 'signedIn' ? 'check_restore_file' : 'check_recovery_file', {
    request,
  });
}

/** Keeps the current records, then puts the checked backup in their place. Ends the session. */
export function restoreBackup(way: RestoreWay, request: RestoreRequest): Promise<RestoreResult> {
  return invoke<RestoreResult>(way === 'signedIn' ? 'restore_backup' : 'restore_recovery_file', {
    request,
  });
}

/** The app version and license note, for every signed-in user. */
export function getAbout(): Promise<AboutInfo> {
  return invoke<AboutInfo>('get_about');
}
