//! Opens the encrypted database when the app starts, upgrades its schema
//! (after a verified safety copy), verifies the audit log's hash chain and
//! reports the status to the UI. It also builds the command context: the
//! database, the authenticator and what the built-in development license
//! grants (M1-07). All rules about keys, migrations, existing records and
//! licenses live in `treasurer-storage` and `treasurer-core`; this module
//! only wires them into the app.
//!
//! Debug builds only: if `BTD_DEV_PROFILE` is set, the app uses a disposable
//! development profile (a throwaway folder and key) instead of the real
//! database and key. Release builds do not contain that code.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use treasurer_core::Entitlements;
use treasurer_core::auth::CredentialHasher;
use treasurer_storage::{
    AuditChainStatus, Authenticator, CommandContext, CommandError, CommandErrorKind,
    CredentialStoreKeyProvider, DATABASE_FILE_NAME, Database, Migrator, SAFETY_COPY_FOLDER,
    close_stale_sessions, role_matrix_differences,
};

/// What the app holds for its whole run.
pub struct DatabaseState {
    /// The database, the authenticator, the session and the entitlements,
    /// behind one lock. Every command goes through it (M1-08).
    pub context: Mutex<CommandContext>,
    /// What happened when the database was last opened, shown in the UI.
    /// Never locked before `context`, only while holding it.
    status: Mutex<DatabaseStatus>,
}

impl DatabaseState {
    /// What happened when the database was last opened.
    pub fn status(&self) -> Result<MutexGuard<'_, DatabaseStatus>, CommandError> {
        self.status
            .lock()
            .map_err(|_| CommandError::new(CommandErrorKind::Failed))
    }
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
    /// Result of the audit log tamper check (decision 0004).
    pub audit: AuditSummary,
    /// Name of the disposable development profile in use (debug builds
    /// only), or `None` when the real database is used.
    pub dev_profile: Option<String>,
    /// Set if the stored copy of the role matrix (`role_permissions`)
    /// differs from the compiled matrix. Decisions always use the compiled
    /// matrix, so this is a warning only (decision 0006).
    pub role_matrix_problem: Option<String>,
    /// `true` while no Administrator exists, so the first-run setup wizard
    /// must run (M1-14). Read again at every `get_database_status` call.
    pub setup_needed: bool,
    /// `true` if a backup can be restored without a login (M4-06, decision
    /// 0019, rule 18). Read again at every `get_database_status` call.
    pub restore_offered: bool,
}

/// State of the audit log's hash chain at startup.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AuditState {
    /// Not checked, because the database could not be opened, was damaged
    /// or could not be upgraded, or the check itself could not run.
    NotChecked,
    /// Checked; no sign of tampering.
    Intact,
    /// Checked; tampering or damage found. The app still opens and can be
    /// used, but no new audit entry (and so no change) can be saved.
    Broken,
}

/// Audit log tamper check result sent to the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditSummary {
    pub state: AuditState,
    /// Number of entries read.
    pub entries: Option<u64>,
    /// Time taken by the check.
    pub check_microseconds: Option<u64>,
    /// Plain-language description of the problem, or why it was not checked.
    pub problem: Option<String>,
}

impl AuditSummary {
    fn not_checked() -> Self {
        Self {
            state: AuditState::NotChecked,
            entries: None,
            check_microseconds: None,
            problem: None,
        }
    }

    /// Verifies the chain on `database` and keeps the result on it too
    /// ([`Database::audit_status`]), for the modules that write later.
    fn check(database: &mut Database) -> Self {
        let report = match database.verify_audit_chain() {
            Ok(report) => report,
            Err(error) => {
                return Self {
                    problem: Some(format!("The audit log tamper check could not run. {error}")),
                    ..Self::not_checked()
                };
            }
        };
        let (state, problem) = match database.audit_status() {
            AuditChainStatus::Intact { .. } => (AuditState::Intact, None),
            AuditChainStatus::Broken(problem) => (
                AuditState::Broken,
                Some(format!(
                    "The audit log failed its tamper check: {}. The records may have been \
                     changed outside the app. You can keep using the app to look at records, \
                     but new changes cannot be saved until this is resolved. Keep a copy of the \
                     database file and ask for help.",
                    problem.description()
                )),
            ),
            AuditChainStatus::NotChecked => (AuditState::NotChecked, None),
        };
        Self {
            state,
            entries: Some(report.entries),
            check_microseconds: Some(micros(report.duration)),
            problem,
        }
    }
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
            audit: AuditSummary::not_checked(),
            dev_profile: None,
            role_matrix_problem: None,
            setup_needed: false,
            restore_offered: false,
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
    let (database, status) = open_and_log(app);
    let mut context = CommandContext::new(
        database,
        Authenticator::new(CredentialHasher::standard()),
        licensed_entitlements(),
    );
    // Without a place there is no key store, so nothing can be restored.
    if let Ok(location) = locate(app) {
        context = context.with_database_place(
            location.folder.join(DATABASE_FILE_NAME),
            Arc::new(location.keys),
        );
    }
    DatabaseState {
        context: Mutex::new(context),
        status: Mutex::new(status),
    }
}

/// Opens the database again after a restore closed it, with the same checks
/// as at startup, and updates the status.
pub fn reopen(app: &AppHandle, state: &DatabaseState) -> Option<Database> {
    let (database, status) = open_and_log(app);
    if let Ok(mut current) = state.status.lock() {
        *current = status;
    }
    database
}

fn open_and_log(app: &AppHandle) -> (Option<Database>, DatabaseStatus) {
    let (database, status) = open(app);
    match status.health {
        DatabaseHealth::Ready => log::info!(
            "database ready: dev_profile={:?}, created={}, open_us={:?}, check_us={:?}, schema_version={:?}, upgraded_from={:?}, safety_copy={}",
            status.dev_profile,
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
    match status.audit.state {
        AuditState::Intact => log::info!(
            "audit chain intact: entries={:?}, check_us={:?}",
            status.audit.entries,
            status.audit.check_microseconds
        ),
        AuditState::Broken => log::warn!(
            "audit chain broken: {}",
            status.audit.problem.as_deref().unwrap_or_default()
        ),
        AuditState::NotChecked => log::warn!(
            "audit chain not checked: {}",
            status
                .audit
                .problem
                .as_deref()
                .unwrap_or("database not ready")
        ),
    }
    (database, status)
}

/// What the built-in development license grants (M1-07, decision 0007).
/// Development licensing only: commercial licenses come in Milestone 9. If
/// the license cannot be checked, only the platform features are on, so
/// users can still log in, log out and lock.
fn licensed_entitlements() -> Entitlements {
    match treasurer_core::license::built_in_development_license(treasurer_core::today_ph()) {
        Ok(license) => {
            log::info!(
                "development license: edition={}, commercial={}",
                license.edition.key(),
                license.is_commercial()
            );
            license.entitlements()
        }
        Err(error) => {
            log::warn!("development license not accepted: {error}");
            Entitlements::platform_only()
        }
    }
}

/// Where the database file and its key are kept.
struct Location {
    folder: PathBuf,
    keys: CredentialStoreKeyProvider,
    dev_profile: Option<String>,
}

/// The real database folder and key, or, in a debug build with
/// `BTD_DEV_PROFILE` set, a disposable development profile.
fn locate(app: &AppHandle) -> Result<Location, String> {
    #[cfg(debug_assertions)]
    if let Some(profile) = dev_profile_from_env()? {
        let keys = CredentialStoreKeyProvider::windows_with_target(&profile.credential_target())
            .map_err(|error| error.to_string())?;
        return Ok(Location {
            folder: profile.data_folder(&std::env::temp_dir()),
            keys,
            dev_profile: Some(profile.name().to_owned()),
        });
    }
    let folder = app
        .path()
        .app_local_data_dir()
        .map_err(|_| String::from("The app's data folder could not be found."))?;
    let keys = CredentialStoreKeyProvider::windows().map_err(|error| error.to_string())?;
    Ok(Location {
        folder,
        keys,
        dev_profile: None,
    })
}

/// Reads `BTD_DEV_PROFILE`. Compiled into debug builds only. An invalid
/// name is an error, never a quiet fall back to the real database.
#[cfg(debug_assertions)]
fn dev_profile_from_env() -> Result<Option<treasurer_storage::DevProfile>, String> {
    let invalid = || treasurer_storage::StorageError::InvalidDevProfile.to_string();
    match std::env::var_os(treasurer_storage::DEV_PROFILE_ENV) {
        None => Ok(None),
        Some(value) => {
            let value = value.to_str().ok_or_else(invalid)?;
            treasurer_storage::DevProfile::parse(value)
                .map(Some)
                .map_err(|_| invalid())
        }
    }
}

fn open(app: &AppHandle) -> (Option<Database>, DatabaseStatus) {
    let location = match locate(app) {
        Ok(location) => location,
        Err(message) => return (None, DatabaseStatus::error(message)),
    };
    let dev_profile = location.dev_profile.clone();
    let (database, status) = open_at(location);
    (
        database,
        DatabaseStatus {
            dev_profile,
            ..status
        },
    )
}

fn open_at(location: Location) -> (Option<Database>, DatabaseStatus) {
    let Location { folder, keys, .. } = location;
    if std::fs::create_dir_all(&folder).is_err() {
        return (
            None,
            DatabaseStatus::error("The app's data folder could not be created.".into()),
        );
    }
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
        audit: AuditSummary::not_checked(),
        dev_profile: None,
        role_matrix_problem: None,
        setup_needed: false,
        restore_offered: false,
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
            // A broken chain is reported, never blocking: the app still opens.
            let audit = AuditSummary::check(&mut database);
            // Sessions left open by a crash or power cut are closed and
            // audited (nothing is written if the audit chain is broken).
            match close_stale_sessions(&mut database, treasurer_core::auth::Moment::now().utc) {
                Ok(0) => {}
                Ok(closed) => log::info!("closed {closed} session(s) left open"),
                Err(error) => log::warn!("open sessions could not be closed: {error}"),
            }
            let role_matrix_problem = role_matrix_check(&database);
            let status = DatabaseStatus {
                message,
                audit,
                role_matrix_problem,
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

/// Compares the stored role matrix with the compiled one (decision 0006).
fn role_matrix_check(database: &Database) -> Option<String> {
    match role_matrix_differences(database.connection()) {
        Ok(differences) if differences.is_empty() => None,
        Ok(differences) => {
            for difference in &differences {
                log::warn!("role matrix: {}", difference.description());
            }
            Some(format!(
                "The stored list of role permissions was changed outside the app ({} \
                 difference(s)). The app ignores it and uses its built-in permissions, so no \
                 one gained access. Ask for help.",
                differences.len()
            ))
        }
        Err(error) => {
            log::warn!("role matrix could not be checked: {error}");
            Some("The stored list of role permissions could not be checked.".into())
        }
    }
}

/// Closes the database cleanly when the app exits, so the write-ahead log is
/// folded back into the main file.
pub fn close_on_exit(app: &AppHandle) {
    let Some(state) = app.try_state::<DatabaseState>() else {
        return;
    };
    let database = match state.context.lock() {
        Ok(mut context) => context.take_database(),
        Err(_) => None,
    };
    if let Some(database) = database
        && let Err(error) = database.close()
    {
        log::warn!("database did not close cleanly: {error}");
    }
}
