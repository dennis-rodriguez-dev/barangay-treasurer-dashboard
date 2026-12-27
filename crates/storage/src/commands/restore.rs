//! The restore commands (M4-05, M4-06, decision 0019). There are two sets
//! with the same steps: choose the file, check it, confirm.
//!
//! - **Signed in:** `backup.restore`, through the guard like every command.
//! - **Recovery:** public, because nobody can log in. Every call asks
//!   [`restore::allowed_without_login`] again, so a call from anywhere else
//!   is refused.
//!
//! The file comes from the Windows file window that the Tauri shell opens.
//! The UI is told its name but can never send one.

use std::path::PathBuf;

use treasurer_core::auth::Moment;

use super::backup::date_and_time;
use super::guard::{CommandContext, CommandSpec};
use super::table;
use super::types::{
    CheckRestoreRequest, CommandError, CommandErrorKind, RestoreFileInfo, RestorePreview,
    RestoreRequest, RestoreResult,
};
use crate::database::Database;
use crate::error::StorageError;
use crate::restore;
use crate::safety_copy::SAFETY_COPY_FOLDER;

/// `choose_restore_file`: keeps the backup file the Administrator picked.
/// The shell calls it with `None` before it opens the file window, and again
/// with the answer. `None` keeps the file picked before.
pub fn choose_restore_file(
    context: &mut CommandContext,
    picked: Option<PathBuf>,
    now: Moment,
) -> Result<RestoreFileInfo, CommandError> {
    signed_in(context, &table::CHOOSE_RESTORE_FILE, now)?;
    Ok(choose(context, picked))
}

/// `check_restore_file`: checks the picked file and its password.
pub fn check_restore_file(
    context: &mut CommandContext,
    request: CheckRestoreRequest,
    now: Moment,
) -> Result<RestorePreview, CommandError> {
    signed_in(context, &table::CHECK_RESTORE_FILE, now)?;
    check(context, &request)
}

/// `restore_backup`: replaces the records with the checked backup. `reopen`
/// opens the database again as at start-up; it runs whenever the database
/// was closed, also after a failure.
pub fn restore_backup(
    context: &mut CommandContext,
    request: RestoreRequest,
    reopen: impl FnOnce() -> Option<Database>,
    now: Moment,
) -> Result<RestoreResult, CommandError> {
    let username = signed_in(context, &table::RESTORE_BACKUP, now)?;
    confirm(context, &request, Some(&username), reopen)
}

/// `choose_recovery_file`: [`choose_restore_file`] without a login.
pub fn choose_recovery_file(
    context: &mut CommandContext,
    picked: Option<PathBuf>,
) -> Result<RestoreFileInfo, CommandError> {
    recovery(context, &table::CHOOSE_RECOVERY_FILE)?;
    Ok(choose(context, picked))
}

/// `check_recovery_file`: [`check_restore_file`] without a login.
pub fn check_recovery_file(
    context: &mut CommandContext,
    request: CheckRestoreRequest,
) -> Result<RestorePreview, CommandError> {
    recovery(context, &table::CHECK_RECOVERY_FILE)?;
    check(context, &request)
}

/// `restore_recovery_file`: [`restore_backup`] without a login.
pub fn restore_recovery_file(
    context: &mut CommandContext,
    request: RestoreRequest,
    reopen: impl FnOnce() -> Option<Database>,
) -> Result<RestoreResult, CommandError> {
    recovery(context, &table::RESTORE_RECOVERY_FILE)?;
    confirm(context, &request, None, reopen)
}

impl CommandContext {
    /// `true` if a backup can be restored without a login now (rule 18), so
    /// the UI can offer it. The recovery commands ask again.
    pub fn restore_allowed_without_login(&mut self) -> bool {
        let Some((path, keys)) = self.restore.place.clone() else {
            return false;
        };
        restore::allowed_without_login(self.database_mut().as_deref(), &path, keys.as_ref())
    }
}

/// The guard's checks. Returns the signed-in user's username.
fn signed_in(
    context: &mut CommandContext,
    spec: &CommandSpec,
    now: Moment,
) -> Result<String, CommandError> {
    context.run(spec, now, |guarded| Ok(guarded.user.username))
}

fn recovery(context: &mut CommandContext, spec: &CommandSpec) -> Result<(), CommandError> {
    let allowed = context.restore_allowed_without_login();
    context.run_public(spec, |_| {
        if allowed {
            Ok(())
        } else {
            Err(StorageError::RestoreNeedsLogin.into())
        }
    })
}

fn choose(context: &mut CommandContext, picked: Option<PathBuf>) -> RestoreFileInfo {
    let state = &mut context.restore;
    if picked.is_some() {
        // What was checked is no longer what is picked.
        state.prepared = None;
        state.file = picked;
    }
    RestoreFileInfo {
        file: state.file.as_ref().map(|file| file.display().to_string()),
    }
}

fn check(
    context: &mut CommandContext,
    request: &CheckRestoreRequest,
) -> Result<RestorePreview, CommandError> {
    context.restore.prepared = None;
    let Some(file) = context.restore.file.clone() else {
        return Err(failed("Choose the backup file first."));
    };
    let Some((path, keys)) = context.restore.place.clone() else {
        return Err(CommandError::new(CommandErrorKind::DatabaseUnavailable));
    };
    let prepared = restore::prepare(
        &file,
        request.password.expose(),
        &path,
        context.database_mut().as_deref(),
        keys.as_ref(),
    )?;
    let summary = prepared.summary();
    let (barangay_name, place) = summary.barangay.as_ref().map_or_else(
        || ("Barangay profile not set up".to_owned(), None),
        |barangay| {
            (
                barangay.barangay_name.clone(),
                Some(format!("{}, {}", barangay.municipality, barangay.province)),
            )
        },
    );
    let preview = RestorePreview {
        file_name: prepared.backup_name().to_owned(),
        barangay_name,
        place,
        newest_record: date_and_time(summary.newest_record),
        upgraded: summary.upgraded,
        kept_in: path.exists().then(|| {
            path.with_file_name(SAFETY_COPY_FOLDER)
                .display()
                .to_string()
        }),
    };
    context.restore.prepared = Some(prepared);
    Ok(preview)
}

fn confirm(
    context: &mut CommandContext,
    request: &RestoreRequest,
    username: Option<&str>,
    reopen: impl FnOnce() -> Option<Database>,
) -> Result<RestoreResult, CommandError> {
    if !request.confirmed {
        return Err(failed(
            "Confirm that you want to restore this backup. Nothing was changed.",
        ));
    }
    let Some((path, keys)) = context.restore.place.clone() else {
        return Err(CommandError::new(CommandErrorKind::DatabaseUnavailable));
    };
    let Some(prepared) = context.restore.prepared.take() else {
        return Err(failed("Check the backup file first. Nothing was changed."));
    };
    let result = restore::replace(
        context.database_slot(),
        prepared,
        &path,
        keys.as_ref(),
        username,
    );
    if context.database_slot().is_none() {
        // The accounts may be different now, so nobody stays signed in.
        context.forget_session();
        *context.database_slot() = reopen();
    }
    let kept = result?;
    context.restore.file = None;
    Ok(RestoreResult {
        kept: kept.map(|path| path.display().to_string()),
    })
}

fn failed(message: &str) -> CommandError {
    CommandError {
        kind: CommandErrorKind::Failed,
        message: message.to_owned(),
    }
}
