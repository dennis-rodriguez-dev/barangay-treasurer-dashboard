//! The backup commands (M4-02, M4-03, decision 0019). Each runs through the
//! guard like every other command.
//!
//! The folder comes from the Windows folder window that the Tauri shell
//! opens, and is kept in the command context. The UI is told its name but
//! can never send one, so it cannot make the app write anywhere else.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use treasurer_core::auth::{MIN_BACKUP_PASSWORD_CHARS, Moment};
use treasurer_core::{Entitlements, Permission, Role, format_long_date, to_ph_time};

use super::guard::{CommandContext, Guarded};
use super::table;
use super::types::{BackupInfo, BackupResult, CommandError, CommandErrorKind, CreateBackupRequest};
use crate::backup;
use crate::error::StorageError;

/// `get_backup_info`: the last backup's date and the chosen folder.
pub fn get_backup_info(
    context: &mut CommandContext,
    now: Moment,
) -> Result<BackupInfo, CommandError> {
    let folder = context.backup_folder().cloned();
    context.run(&table::GET_BACKUP_INFO, now, |guarded| {
        info(&guarded, folder)
    })
}

/// `choose_backup_folder`: keeps the folder the user picked. The shell calls
/// it with `None` before it opens the folder window, so nobody who may not
/// back up sees one, and again with the answer. `None` keeps the folder
/// chosen before.
pub fn choose_backup_folder(
    context: &mut CommandContext,
    picked: Option<PathBuf>,
    now: Moment,
) -> Result<BackupInfo, CommandError> {
    let folder = picked.or_else(|| context.backup_folder().cloned());
    let result = context.run(&table::CHOOSE_BACKUP_FOLDER, now, |guarded| {
        info(&guarded, folder.clone())
    })?;
    context.set_backup_folder(folder);
    Ok(result)
}

/// `create_backup`: saves an encrypted backup in the chosen folder.
pub fn create_backup(
    context: &mut CommandContext,
    request: CreateBackupRequest,
    now: Moment,
) -> Result<BackupResult, CommandError> {
    let folder = context.backup_folder().cloned();
    let cost = context.backup_cost();
    context.run(&table::CREATE_BACKUP, now, |guarded| {
        let folder = folder.ok_or_else(|| CommandError {
            kind: CommandErrorKind::Failed,
            message: "Choose a folder for the backup first.".to_owned(),
        })?;
        let path = backup::create_backup(
            guarded.database,
            &guarded.actor,
            &folder,
            request.password.expose(),
            cost,
            now.utc,
        )?;
        Ok(BackupResult {
            file_name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            info: info(&guarded, Some(folder))?,
        })
    })
}

/// The last backup in words for the dashboard, or `None` for a user who
/// cannot make one.
pub(super) fn dashboard_label(
    connection: &Connection,
    role: Role,
    entitlements: &Entitlements,
) -> Result<Option<String>, StorageError> {
    if role.allows(Permission::BackupCreate)
        && entitlements.is_enabled(treasurer_core::Feature::BackupRestore)
    {
        last_backup_label(connection).map(Some)
    } else {
        Ok(None)
    }
}

fn info(guarded: &Guarded<'_>, folder: Option<PathBuf>) -> Result<BackupInfo, CommandError> {
    Ok(BackupInfo {
        last_backup: last_backup_label(guarded.database.connection())?,
        folder: folder.map(|folder| folder.display().to_string()),
        min_password_chars: u32::try_from(MIN_BACKUP_PASSWORD_CHARS).unwrap_or(u32::MAX),
    })
}

fn last_backup_label(connection: &Connection) -> Result<String, StorageError> {
    Ok(backup::last_backup(connection)?.map_or_else(|| "Never".to_owned(), date_and_time))
}

/// For example `Saturday, 26 December 2026, 10:12 AM`, in Philippine time.
pub(super) fn date_and_time(at: DateTime<Utc>) -> String {
    let at = to_ph_time(at);
    format!(
        "{}, {}",
        format_long_date(at.date_naive()),
        at.format("%-I:%M %p")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_is_in_philippine_time() {
        let at = DateTime::parse_from_rfc3339("2026-12-25T16:05:00Z").unwrap();
        assert_eq!(
            date_and_time(at.with_timezone(&Utc)),
            "Saturday, 26 December 2026, 12:05 AM"
        );
    }
}
