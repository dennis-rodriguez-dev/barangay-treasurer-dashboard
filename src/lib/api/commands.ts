import { invoke } from '@tauri-apps/api/core';
import type {
  AboutInfo,
  AccountSeedResult,
  AccountsInfo,
  AuditLogInfo,
  ChangePasswordRequest,
  ChangeUserRoleRequest,
  CompleteSetupRequest,
  CreateAccountRequest,
  CommandError,
  CreateFiscalYearRequest,
  CreateFundRequest,
  CreateUserRequest,
  DashboardInfo,
  FiscalYearsInfo,
  FundTemplateResult,
  FundsInfo,
  ListAccountsRequest,
  ListAuditLogRequest,
  LoginRequest,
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
  SetupResponse,
  SettingsInfo,
  UpdateAccountRequest,
  UpdateFundRequest,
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

/** The app version and license note, for every signed-in user. */
export function getAbout(): Promise<AboutInfo> {
  return invoke<AboutInfo>('get_about');
}
