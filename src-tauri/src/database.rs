//! Opens the encrypted database when the app starts, upgrades its schema
//! (after a verified safety copy) and reports the status to the UI. All rules
//! about keys, migrations and existing records live in `treasurer-storage`;
//! this module only wires them into the app.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use treasurer_storage::{
    CredentialStoreKeyProvider, DATABASE_FILE_NAME, Database, Migrator, SAFETY_COPY_FOLDER,
};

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
    /// Schema version of the open database, if it was read.
    pub schema_version: Option<u32>,
    /// Version before this start's upgrade, if an upgrade ran.
    pub upgraded_from: Option<u32>,
    /// Where the verified safety copy taken before the upgrade was saved.
    pub safety_copy: Option<String>,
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
            schema_version: None,
            upgraded_from: None,
            safety_copy: None,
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
            "database ready: created={}, open_us={:?}, check_us={:?}, schema_version={:?}, upgraded_from={:?}, safety_copy={}",
            status.created,
            status.open_microseconds,
            status.check_microseconds,
            status.schema_version,
            status.upgraded_from,
            status.safety_copy.is_some()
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

    let mut database = opened.database;
    let started = std::time::Instant::now();
    let report = database.check_integrity();
    let check_time = started.elapsed();
    let base = DatabaseStatus {
        health: DatabaseHealth::Ready,
        message: String::new(),
        created: opened.created,
        open_microseconds: Some(micros(opened.open_time)),
        check_microseconds: Some(micros(check_time)),
        problem_count: 0,
        schema_version: database.schema_version().ok(),
        upgraded_from: None,
        safety_copy: None,
    };
    let report = match report {
        Ok(report) => report,
        Err(error) => {
            // Never upgrade a database whose health is unknown.
            let status = DatabaseStatus {
                health: DatabaseHealth::IntegrityProblem,
                message: format!(
                    "The integrity check could not finish, so the database was not upgraded. {error}"
                ),
                check_microseconds: None,
                ..base
            };
            return (Some(database), status);
        }
    };
    if !report.is_ok() {
        let status = DatabaseStatus {
            health: DatabaseHealth::IntegrityProblem,
            message: "The database is open, but the integrity check found damage, so it was \
                      not upgraded. Do not record new transactions. Keep a copy of the \
                      database file and restore from a backup, or ask for help."
                .into(),
            problem_count: report.problem_count(),
            ..base
        };
        return (Some(database), status);
    }

    // Healthy: bring the schema up to date. A safety copy is made and
    // verified first; if that or the upgrade fails, nothing is changed and
    // the database is not used.
    match Migrator::shipped().run(&mut database, &folder.join(SAFETY_COPY_FOLDER)) {
        Ok(migration) => {
            let upgraded = !migration.applied.is_empty();
            let message = match (opened.created, upgraded, &migration.safety_copy) {
                (true, _, _) => {
                    "A new encrypted database was created and set up. The integrity check passed."
                        .to_string()
                }
                (false, true, Some(_)) => format!(
                    "The encrypted database is open and was upgraded from version {} to {}. \
                     A verified safety copy was saved first. The integrity check passed.",
                    migration.from_version, migration.to_version
                ),
                (false, true, None) => format!(
                    "The encrypted database is open and was set up (version {}). \
                     The integrity check passed.",
                    migration.to_version
                ),
                (false, false, _) => {
                    "The encrypted database is open. The integrity check passed.".to_string()
                }
            };
            let status = DatabaseStatus {
                message,
                schema_version: Some(migration.to_version),
                upgraded_from: upgraded.then_some(migration.from_version),
                safety_copy: migration.safety_copy.map(|path| path.display().to_string()),
                ..base
            };
            (Some(database), status)
        }
        Err(error) => {
            if let Err(close_error) = database.close() {
                log::warn!("database did not close cleanly: {close_error}");
            }
            (None, DatabaseStatus::error(error.to_string()))
        }
    }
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
