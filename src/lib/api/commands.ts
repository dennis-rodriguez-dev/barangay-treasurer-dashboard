import { invoke } from '@tauri-apps/api/core';
import type {
  ChangePasswordRequest,
  CommandError,
  DashboardInfo,
  LoginRequest,
  RecoveryResetRequest,
  RecoveryResetResponse,
  SessionInfo,
  SetFeatureEnabledRequest,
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
