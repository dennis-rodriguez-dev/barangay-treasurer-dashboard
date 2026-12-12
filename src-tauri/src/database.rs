//! Opens the encrypted database when the app starts and reports its status
//! to the UI. All rules about keys and existing records live in
//! `treasurer-storage`; this module only wires them into the app.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use treasurer_storage::{CredentialStoreKeyProvider, DATABASE_FILE_NAME, Database};

/// Database held by the app for its whole run.
pub struct DatabaseState {
    /// The open database, or `None` if it could not be opened.
    pub database: Mutex<Option<Database>>,
    /// What happened at startup, shown in the UI.
    pub status: DatabaseStatus,
}

/// Overall result of opening the database at startup.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DatabaseHealth {
    /// Opened and the integrity check found no problem.
    Ready,
    /// Opened, but the integrity check found problems.
    IntegrityProblem,
    /// Could not be opened. Nothing on disk was changed.
    Error,
}

/// Startup status sent to the UI by `get_database_status`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStatus {
    pub health: DatabaseHealth,
    /// Plain-language message for the user.
    pub message: String,
    /// `true` if a new, empty database was created on this start.
    pub created: bool,
    /// Time to read the key, unlock and configure the database.
    pub open_microseconds: Option<u64>,
    /// Time taken by the integrity check.
    pub check_microseconds: Option<u64>,
    /// Number of problems found by the integrity check.
    pub problem_count: usize,
}

impl DatabaseStatus {
    fn error(message: String) -> Self {
        Self {
            health: DatabaseHealth::Error,
            message,
            created: false,
            open_microseconds: None,
            check_microseconds: None,
            problem_count: 0,
        }
    }
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

/// Opens (or, on a genuine first run, creates) the database in the per-user
/// local app data folder and runs the integrity check. Never panics: any
/// failure becomes an error status so the app can still start and explain it.
pub fn open_at_startup(app: &AppHandle) -> DatabaseState {
    let (database, status) = open(app);
    match status.health {
        DatabaseHealth::Ready => log::info!(
            "database ready: created={}, open_us={:?}, check_us={:?}",
            status.created,
            status.open_microseconds,
            status.check_microseconds
        ),
        DatabaseHealth::IntegrityProblem => log::warn!(
            "database integrity check found {} problem(s)",
            status.problem_count
        ),
        DatabaseHealth::Error => log::error!("database not opened: {}", status.message),
    }
    DatabaseState {
        database: Mutex::new(database),
        status,
    }
}

fn open(app: &AppHandle) -> (Option<Database>, DatabaseStatus) {
    let folder = match app.path().app_local_data_dir() {
        Ok(folder) => folder,
        Err(_) => {
            return (
                None,
                DatabaseStatus::error("The app's data folder could not be found.".into()),
            );
        }
    };
    if std::fs::create_dir_all(&folder).is_err() {
        return (
            None,
            DatabaseStatus::error("The app's data folder could not be created.".into()),
        );
    }
    let keys = match CredentialStoreKeyProvider::windows() {
        Ok(keys) => keys,
        Err(error) => return (None, DatabaseStatus::error(error.to_string())),
    };
    let opened = match Database::open_or_create(&folder.join(DATABASE_FILE_NAME), &keys) {
        Ok(opened) => opened,
        Err(error) => return (None, DatabaseStatus::error(error.to_string())),
    };

    let started = std::time::Instant::now();
    let report = opened.database.check_integrity();
    let check_time = started.elapsed();
    let status = match report {
        Ok(report) if report.is_ok() => DatabaseStatus {
            health: DatabaseHealth::Ready,
            message: if opened.created {
                "A new encrypted database was created. The integrity check passed.".into()
            } else {
                "The encrypted database is open. The integrity check passed.".into()
            },
            created: opened.created,
            open_microseconds: Some(micros(opened.open_time)),
            check_microseconds: Some(micros(check_time)),
            problem_count: 0,
        },
        Ok(report) => DatabaseStatus {
            health: DatabaseHealth::IntegrityProblem,
            message: "The database is open, but the integrity check found damage. \
                      Do not record new transactions. Keep a copy of the database file \
                      and restore from a backup, or ask for help."
                .into(),
            created: opened.created,
            open_microseconds: Some(micros(opened.open_time)),
            check_microseconds: Some(micros(check_time)),
            problem_count: report.problem_count(),
        },
        Err(error) => DatabaseStatus {
            health: DatabaseHealth::IntegrityProblem,
            message: format!("The integrity check could not finish. {error}"),
            created: opened.created,
            open_microseconds: Some(micros(opened.open_time)),
            check_microseconds: None,
            problem_count: 0,
        },
    };
    (Some(opened.database), status)
}

/// Returns the startup database status.
///
/// This command runs before anyone logs in, so it has no session or
/// permission check. It returns only the status, never any records. When the
/// command guard is added (M1-08) it is registered as a public command.
#[tauri::command]
pub fn get_database_status(state: tauri::State<'_, DatabaseState>) -> DatabaseStatus {
    state.status.clone()
}

/// Closes the database cleanly when the app exits, so the write-ahead log is
/// folded back into the main file.
pub fn close_on_exit(app: &AppHandle) {
    let Some(state) = app.try_state::<DatabaseState>() else {
        return;
    };
    let database = match state.database.lock() {
        Ok(mut guard) => guard.take(),
        Err(_) => None,
    };
    if let Some(database) = database
        && let Err(error) = database.close()
    {
        log::warn!("database did not close cleanly: {error}");
    }
}
