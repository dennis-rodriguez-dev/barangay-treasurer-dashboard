//! The app's Tauri commands (M1-08). Each one is a single call into
//! `treasurer_storage::commands`, where the guard checks the session, then
//! the feature, then the permission, before the service runs. No rule is
//! decided here. Every command registered in `lib.rs` must be in the
//! command table (`treasurer_storage::commands::table`); a test checks it.
//!
//! Commands that hash a password run on a background thread (`async`), so
//! the window stays responsive during the deliberate Argon2id delay.

use std::sync::MutexGuard;

use tauri::State;
use treasurer_core::auth::Moment;
use treasurer_storage::CommandContext;
use treasurer_storage::commands::{
    self as guarded, ChangePasswordRequest, CommandError, CommandErrorKind, DashboardInfo,
    LoginRequest, RecoveryResetRequest, RecoveryResetResponse, SessionInfo,
    SetFeatureEnabledRequest, table,
};

use crate::database::{DatabaseState, DatabaseStatus};

fn context<'a>(
    state: &'a State<'_, DatabaseState>,
) -> Result<MutexGuard<'a, CommandContext>, CommandError> {
    state
        .context
        .lock()
        .map_err(|_| CommandError::new(CommandErrorKind::Failed))
}

/// Returns the startup database status. Public: it runs before anyone logs
/// in and returns only the status, never any records.
#[tauri::command]
pub fn get_database_status(
    state: State<'_, DatabaseState>,
) -> Result<DatabaseStatus, CommandError> {
    context(&state)?.run_public(&table::GET_DATABASE_STATUS, |_| Ok(state.status.clone()))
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
