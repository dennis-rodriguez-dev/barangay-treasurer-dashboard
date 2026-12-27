//! Numbered, forward-only schema migrations (decision 0003).
//!
//! # Rules
//!
//! - Migrations are SQL files in `crates/storage/migrations/`, embedded in the
//!   app at build time and numbered 1, 2, 3 … with no gaps.
//! - A migration that has been merged into `main` is **frozen**: it is never
//!   edited or removed. Every schema change is a new migration. Each database
//!   records a SHA-256 checksum of every migration applied to it, and the
//!   runner refuses a database whose recorded checksum differs from the
//!   shipped file.
//! - All pending migrations run in **one** transaction together with their
//!   `schema_version` rows. Either the database reaches the new version, or
//!   nothing in it changed.
//! - Before migrating a database that holds anything, a verified safety copy
//!   is made ([`crate::safety_copy`]). If the copy cannot be made or verified,
//!   nothing is migrated.
//! - The runner refuses to touch a database that is damaged, was made by a
//!   newer version of the app, or whose audit log protection is missing.

use std::path::{Path, PathBuf};

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};

use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::safety_copy::{self, SafetyCopy};

/// One schema migration.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// Its number, starting at 1.
    pub version: u32,
    /// Short name, for example `baseline`.
    pub name: &'static str,
    /// The SQL, run as one batch.
    pub sql: &'static str,
}

impl Migration {
    /// SHA-256 of the SQL as lowercase hex. Line endings are normalised to
    /// `\n` first, so a Windows checkout with CRLF gives the same checksum.
    pub fn checksum(&self) -> String {
        let normalised = self.sql.replace("\r\n", "\n");
        crate::lowercase_hex(&Sha256::digest(normalised.as_bytes()))
    }
}

/// The migrations shipped with this version of the app, in order.
///
/// Add new migrations at the end. Never edit or remove one that is in `main`.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "baseline",
        sql: include_str!("../migrations/0001_baseline.sql"),
    },
    Migration {
        version: 2,
        name: "role_permissions",
        sql: include_str!("../migrations/0002_role_permissions.sql"),
    },
    Migration {
        version: 3,
        name: "official_receipts",
        sql: include_str!("../migrations/0003_official_receipts.sql"),
    },
    Migration {
        version: 4,
        name: "rcd",
        sql: include_str!("../migrations/0004_rcd.sql"),
    },
    Migration {
        version: 5,
        name: "deposits",
        sql: include_str!("../migrations/0005_deposits.sql"),
    },
    Migration {
        version: 6,
        name: "bank_credits",
        sql: include_str!("../migrations/0006_bank_credits.sql"),
    },
    Migration {
        version: 7,
        name: "month_closing",
        sql: include_str!("../migrations/0007_month_closing.sql"),
    },
    Migration {
        version: 8,
        name: "budget",
        sql: include_str!("../migrations/0008_budget.sql"),
    },
    Migration {
        version: 9,
        name: "disbursements",
        sql: include_str!("../migrations/0009_disbursements.sql"),
    },
    Migration {
        version: 10,
        name: "never_replaced",
        sql: include_str!("../migrations/0010_never_replaced.sql"),
    },
];

/// Triggers that make the audit log append-only. Every migration must leave
/// them in place.
pub const AUDIT_TRIGGERS: [&str; 2] = ["audit_log_no_update", "audit_log_no_delete"];

/// Creates the version table. Run inside the migration transaction.
const SCHEMA_VERSION_TABLE: &str = "CREATE TABLE IF NOT EXISTS schema_version (
    version      INTEGER PRIMARY KEY CHECK (version >= 1),
    name         TEXT NOT NULL,
    checksum     TEXT NOT NULL,
    applied_at   TEXT NOT NULL,
    app_version  TEXT NOT NULL
) STRICT;";

/// Where a database stands compared with the migrations of this app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    /// Version the database is at now (0 if no migration was ever applied).
    pub current_version: u32,
    /// Version this app would bring it to.
    pub target_version: u32,
    /// Numbers of the migrations still to apply, in order.
    pub pending: Vec<u32>,
    /// `true` if the database holds any table, so a safety copy is required
    /// before migrating.
    pub has_content: bool,
}

impl MigrationPlan {
    /// `true` if nothing needs to be applied.
    pub fn is_up_to_date(&self) -> bool {
        self.pending.is_empty()
    }
}

/// What [`Migrator::run`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    /// Version before running.
    pub from_version: u32,
    /// Version after running.
    pub to_version: u32,
    /// Numbers of the migrations applied by this run.
    pub applied: Vec<u32>,
    /// The verified safety copy taken before migrating, if one was needed.
    pub safety_copy: Option<PathBuf>,
}

/// Applies a list of migrations to a database.
#[derive(Debug, Clone, Copy)]
pub struct Migrator<'a> {
    migrations: &'a [Migration],
    app_version: &'a str,
}

impl Migrator<'static> {
    /// The migrations shipped with this app.
    pub fn shipped() -> Self {
        Self {
            migrations: MIGRATIONS,
            app_version: env!("CARGO_PKG_VERSION"),
        }
    }
}

impl<'a> Migrator<'a> {
    /// A migrator for a custom list. Used by tests to add a deliberately
    /// failing migration; the app uses [`Migrator::shipped`].
    ///
    /// Refuses a list that is not numbered 1, 2, 3 … with no gaps.
    pub fn new(migrations: &'a [Migration], app_version: &'a str) -> StorageResult<Self> {
        for (index, migration) in migrations.iter().enumerate() {
            let expected =
                u32::try_from(index + 1).map_err(|_| StorageError::MigrationListInvalid)?;
            if migration.version != expected || migration.name.trim().is_empty() {
                return Err(StorageError::MigrationListInvalid);
            }
        }
        Ok(Self {
            migrations,
            app_version,
        })
    }

    /// The highest version in the list.
    pub fn target_version(&self) -> u32 {
        self.migrations.last().map_or(0, |m| m.version)
    }

    /// Reads the database's version and checks it against this app's
    /// migrations. Changes nothing.
    pub fn plan(&self, database: &Database) -> StorageResult<MigrationPlan> {
        plan_on(database.connection(), self.migrations)
    }

    /// Brings the database up to date.
    ///
    /// 1. Checks the version, the checksums and the audit log protection.
    /// 2. If anything is pending and the database holds anything, makes a
    ///    safety copy in `safety_copy_folder` and verifies it. If that fails,
    ///    stops here: nothing is migrated.
    /// 3. Applies every pending migration in one transaction, checks foreign
    ///    keys and the audit log triggers, records the versions, and commits.
    ///    Any failure rolls the whole run back.
    ///
    /// The caller must run the integrity check first and must not call this
    /// for a damaged database; see [`Migrator::run_if_healthy`].
    pub fn run(
        &self,
        database: &mut Database,
        safety_copy_folder: &Path,
    ) -> StorageResult<MigrationReport> {
        let plan = self.plan(database)?;
        if plan.is_up_to_date() {
            return Ok(MigrationReport {
                from_version: plan.current_version,
                to_version: plan.current_version,
                applied: Vec::new(),
                safety_copy: None,
            });
        }

        // Changes made by any other connection after this point would be
        // missing from the safety copy. `data_version` changes when another
        // connection commits, so it is compared again under the write lock.
        let data_version_before = data_version(database.connection())?;
        let safety_copy = if plan.has_content {
            let copy =
                safety_copy::create_verified(database, safety_copy_folder, plan.current_version)?;
            Some(copy)
        } else {
            None
        };

        let to_version = self.apply(database, &plan, data_version_before)?;
        Ok(MigrationReport {
            from_version: plan.current_version,
            to_version,
            applied: plan.pending,
            safety_copy: safety_copy.map(SafetyCopy::into_path),
        })
    }

    /// Runs the integrity check, then [`Migrator::run`] only if the database
    /// is healthy. A damaged database is never migrated.
    pub fn run_if_healthy(
        &self,
        database: &mut Database,
        safety_copy_folder: &Path,
    ) -> StorageResult<MigrationReport> {
        let report = database.check_integrity()?;
        if !report.is_ok() {
            return Err(StorageError::NotMigratedBecauseDamaged);
        }
        self.run(database, safety_copy_folder)
    }

    /// Brings a work copy made for a restore up to date (M4-04). No safety
    /// copy is taken: the copy holds nothing that the backup file does not.
    /// The caller must have run the integrity check. Returns the version it
    /// had before.
    pub(crate) fn upgrade_work_copy(&self, copy: &mut Database) -> StorageResult<u32> {
        let plan = self.plan(copy)?;
        if !plan.is_up_to_date() {
            let data_version = data_version(copy.connection())?;
            self.apply(copy, &plan, data_version)?;
        }
        Ok(plan.current_version)
    }

    /// `true` if the tables, indexes and triggers are exactly those these
    /// migrations make. Line endings are ignored, as in the checksums.
    pub(crate) fn structure_matches(&self, connection: &Connection) -> StorageResult<bool> {
        // Holds no records, so it needs no key and never touches a disk.
        let expected = Connection::open_in_memory()?;
        expected.execute_batch(SCHEMA_VERSION_TABLE)?;
        for migration in self.migrations {
            expected.execute_batch(migration.sql)?;
        }
        let plain = |connection: &Connection| -> StorageResult<Vec<(String, String)>> {
            Ok(safety_copy::structure(connection)?
                .into_iter()
                .map(|(name, sql)| (name, sql.replace('\r', "")))
                .collect())
        };
        Ok(plain(&expected)? == plain(connection)?)
    }

    fn apply(
        &self,
        database: &mut Database,
        plan: &MigrationPlan,
        data_version_before: i64,
    ) -> StorageResult<u32> {
        let applied_at = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let connection = database.connection_mut();
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;

        // Under the write lock: make sure nothing changed since the copy and
        // that another copy of the app has not migrated in the meantime.
        if data_version(&tx)? != data_version_before {
            return Err(StorageError::ChangedDuringMigration);
        }
        let recheck = plan_on(&tx, self.migrations)?;
        if recheck != *plan {
            return Err(StorageError::ChangedDuringMigration);
        }

        tx.execute_batch(SCHEMA_VERSION_TABLE)?;
        for version in &plan.pending {
            let Some(migration) = self.migrations.iter().find(|m| m.version == *version) else {
                return Err(StorageError::MigrationListInvalid);
            };
            tx.execute_batch(migration.sql)
                .map_err(|source| StorageError::MigrationFailed {
                    version: migration.version,
                    source,
                })?;
            tx.execute(
                "INSERT INTO schema_version (version, name, checksum, applied_at, app_version)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (
                    migration.version,
                    migration.name,
                    migration.checksum(),
                    &applied_at,
                    self.app_version,
                ),
            )?;
        }

        let broken_references: i64 =
            tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })?;
        if broken_references > 0 {
            return Err(StorageError::MigrationBrokeReferences);
        }
        if !audit_protection_in_place(&tx)? {
            return Err(StorageError::AuditProtectionMissing);
        }

        tx.commit()?;
        Ok(self.target_version())
    }
}

fn plan_on(connection: &Connection, migrations: &[Migration]) -> StorageResult<MigrationPlan> {
    let table_count: i64 = connection.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
        [],
        |row| row.get(0),
    )?;
    let has_version_table = connection
        .query_row(
            "SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'schema_version'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .is_some();

    let mut applied: Vec<(u32, String)> = Vec::new();
    if has_version_table {
        let mut statement =
            connection.prepare("SELECT version, checksum FROM schema_version ORDER BY version")?;
        let rows = statement.query_map([], |row| Ok((row.get::<_, u32>(0)?, row.get(1)?)))?;
        for row in rows {
            applied.push(row?);
        }
    }

    // Applied versions must be exactly 1, 2, … n, each matching this app's
    // migration of the same number.
    for (index, (version, checksum)) in applied.iter().enumerate() {
        let expected = u32::try_from(index + 1).map_err(|_| StorageError::DatabaseTooNew)?;
        if *version != expected {
            return Err(StorageError::MigrationHistoryInvalid);
        }
        match migrations.iter().find(|m| m.version == *version) {
            None => return Err(StorageError::DatabaseTooNew),
            Some(migration) if migration.checksum() != *checksum => {
                return Err(StorageError::MigrationChanged { version: *version });
            }
            Some(_) => {}
        }
    }

    let current_version = applied.last().map_or(0, |(version, _)| *version);
    if current_version > 0 && !audit_protection_in_place(connection)? {
        return Err(StorageError::AuditProtectionMissing);
    }
    let target_version = migrations.last().map_or(0, |m| m.version);
    Ok(MigrationPlan {
        current_version,
        target_version,
        pending: migrations
            .iter()
            .map(|m| m.version)
            .filter(|version| *version > current_version)
            .collect(),
        has_content: table_count > 0,
    })
}

/// `true` if the audit log exists and both append-only triggers are on it.
fn audit_protection_in_place(connection: &Connection) -> StorageResult<bool> {
    let mut found = 0;
    for name in AUDIT_TRIGGERS {
        let present = connection
            .query_row(
                "SELECT 1 FROM sqlite_schema
                 WHERE type = 'trigger' AND name = ?1 AND tbl_name = 'audit_log'",
                [name],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .is_some();
        if present {
            found += 1;
        }
    }
    Ok(found == AUDIT_TRIGGERS.len())
}

fn data_version(connection: &Connection) -> StorageResult<i64> {
    Ok(connection.query_row("PRAGMA data_version", [], |row| row.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::{MIGRATIONS, Migration, Migrator};

    #[test]
    fn shipped_migrations_are_numbered_without_gaps() {
        assert!(Migrator::new(MIGRATIONS, "test").is_ok());
        assert_eq!(Migrator::shipped().target_version(), 10);
    }

    #[test]
    fn lists_with_gaps_or_bad_numbers_are_refused() {
        let a = Migration {
            version: 1,
            name: "a",
            sql: "",
        };
        let c = Migration {
            version: 3,
            name: "c",
            sql: "",
        };
        assert!(Migrator::new(&[a, c], "test").is_err());
        assert!(Migrator::new(&[c], "test").is_err());
    }

    #[test]
    fn checksum_ignores_windows_line_endings() {
        let lf = Migration {
            version: 1,
            name: "x",
            sql: "CREATE TABLE t (a);\nCREATE TABLE u (b);\n",
        };
        let crlf = Migration {
            sql: "CREATE TABLE t (a);\r\nCREATE TABLE u (b);\r\n",
            ..lf
        };
        assert_eq!(lf.checksum(), crlf.checksum());
        assert_eq!(lf.checksum().len(), 64);
    }

    /// Migration 0001 is frozen (decision 0003). If this test fails, a
    /// shipped migration was edited: undo the edit and add a new migration.
    #[test]
    fn migration_0001_is_frozen() {
        assert_eq!(MIGRATIONS[0].checksum(), FROZEN_0001_CHECKSUM);
    }

    const FROZEN_0001_CHECKSUM: &str =
        "7e1f41f59b588837c32865eb1b94578d0bba5189913e7940c71373644e70e446";

    /// Migration 0002 is frozen once merged (decision 0003).
    #[test]
    fn migration_0002_is_frozen() {
        assert_eq!(MIGRATIONS[1].checksum(), FROZEN_0002_CHECKSUM);
    }

    const FROZEN_0002_CHECKSUM: &str =
        "145a342390078ed952939c15b0e55cea388ac7154342678434fde0554678e552";

    /// Migration 0003 is frozen once merged (decision 0003).
    #[test]
    fn migration_0003_is_frozen() {
        assert_eq!(MIGRATIONS[2].checksum(), FROZEN_0003_CHECKSUM);
    }

    const FROZEN_0003_CHECKSUM: &str =
        "cd4dd0e8217873974991859695cdeb981b3d22c9941534692f969998f6cf7a8f";

    /// Migration 0004 is frozen once merged (decision 0003).
    #[test]
    fn migration_0004_is_frozen() {
        assert_eq!(MIGRATIONS[3].checksum(), FROZEN_0004_CHECKSUM);
    }

    const FROZEN_0004_CHECKSUM: &str =
        "99b4050288dcee13d9151dc83c6d9c0b29e5c3d567ebf1d2659d3dd13b483c69";

    /// Migration 0005 is frozen once merged (decision 0003).
    #[test]
    fn migration_0005_is_frozen() {
        assert_eq!(MIGRATIONS[4].checksum(), FROZEN_0005_CHECKSUM);
    }

    const FROZEN_0005_CHECKSUM: &str =
        "63e01c1d6dc7f34138889785817c135062fb19c550facf452e12bac687fb2e27";

    /// Migration 0006 is frozen once merged (decision 0003).
    #[test]
    fn migration_0006_is_frozen() {
        assert_eq!(MIGRATIONS[5].checksum(), FROZEN_0006_CHECKSUM);
    }

    const FROZEN_0006_CHECKSUM: &str =
        "e26d2dd3a0e1ec60bda6c8107ac5a50bbf43de3a3340ec1b2e73b00c6a63a66c";

    /// Migration 0007 is frozen once merged (decision 0003).
    #[test]
    fn migration_0007_is_frozen() {
        assert_eq!(MIGRATIONS[6].checksum(), FROZEN_0007_CHECKSUM);
    }

    const FROZEN_0007_CHECKSUM: &str =
        "81a48a227d0485f96ada719ab56eca467f0aad663cbe1f439f5cb05c2715a96f";

    /// Migration 0008 is frozen once merged (decision 0003).
    #[test]
    fn migration_0008_is_frozen() {
        assert_eq!(MIGRATIONS[7].checksum(), FROZEN_0008_CHECKSUM);
    }

    const FROZEN_0008_CHECKSUM: &str =
        "aca1f9601f973342f6ee156beefd0da3a9fad39291916bd1f545f30851d4cd1c";

    /// Migration 0009 is frozen once merged (decision 0003).
    #[test]
    fn migration_0009_is_frozen() {
        assert_eq!(MIGRATIONS[8].checksum(), FROZEN_0009_CHECKSUM);
    }

    const FROZEN_0009_CHECKSUM: &str =
        "32416f00c733e90e74df33cf46c6f3c7d9bef439b7583540f61ed23bd5b73b35";

    /// Migration 0010 is frozen once merged (decision 0003).
    #[test]
    fn migration_0010_is_frozen() {
        assert_eq!(MIGRATIONS[9].checksum(), FROZEN_0010_CHECKSUM);
    }

    const FROZEN_0010_CHECKSUM: &str =
        "536fc1ef3bacf28f8b3bd394a04c98c9fde932580d211617b84ba798384020e2";
}
