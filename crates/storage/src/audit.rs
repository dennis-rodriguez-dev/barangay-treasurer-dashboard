//! The audit log service: a tamper-evident, append-only record of who did
//! what, when, with before and after values (decision 0004).
//!
//! # How it protects the record
//!
//! - **Same transaction.** An entry can be written only through
//!   [`crate::Database::write`], inside the same transaction as the change it
//!   describes. Both are committed together, or neither is.
//! - **Append-only.** Migration 0001 has triggers that make SQLite refuse
//!   every `UPDATE` and `DELETE` on `audit_log`.
//! - **Hash chain.** Each entry stores the SHA-256 hash of its own contents
//!   and of the entry before it ([`entry_hash`]). Editing, deleting,
//!   inserting or reordering an entry breaks the chain from that point.
//! - **Chain head.** The newest entry's id and hash are also kept in the
//!   `settings` row [`CHAIN_HEAD_SETTING`], updated in the same transaction,
//!   so deleting the newest entries is detected too.
//! - **Verification.** [`verify_chain`] checks all of the above. The app runs
//!   it at every start, and the writer refuses to extend a chain that has not
//!   been verified or that failed verification.
//!
//! # What it cannot do
//!
//! Someone who has the database key and knows this format can drop the
//! triggers, rewrite entries and recompute every hash and the chain head.
//! Nothing stored only on the same PC can prevent that. The chain makes
//! partial or careless tampering detectable; it is not proof against a
//! determined person with full access. See decision 0004.
//!
//! # Rules for callers
//!
//! Never put passwords, password hashes, recovery codes, session tokens,
//! encryption keys or other secrets in `before_json` or `after_json`. The
//! writer refuses JSON with field names that look like secrets, but that is
//! only a safety net: callers must leave such fields out.

use std::time::{Duration, Instant};

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, Row, Transaction};
use sha2::{Digest, Sha256};

use crate::error::{StorageError, StorageResult};
use crate::migrations::AUDIT_TRIGGERS;

/// `settings` key that holds the newest entry's id and hash, as
/// `"<id>:<hash>"`. Reserved for the audit service: no other code may write
/// it, and the settings screen must not show or edit it.
pub const CHAIN_HEAD_SETTING: &str = "audit.chain_head";

/// The `prev_hash` of the first entry: 64 zeros.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Label at the start of every hash input. The `v1` names the format; a
/// different format would need a new label and a new decision.
const HASH_LABEL: &[u8] = b"barangay-treasurer-audit-v1";

/// The stored fields of one audit entry, as they go into its hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryFields<'a> {
    /// Position in the chain: 1, 2, 3 …
    pub id: i64,
    /// UTC time, `YYYY-MM-DDTHH:MM:SSZ`.
    pub occurred_at: &'a str,
    /// Who did it; `None` for system events.
    pub user_id: Option<i64>,
    /// What was done, `module.verb`, for example `user.create`.
    pub action: &'a str,
    /// Kind of record affected, for example `user`.
    pub entity_type: &'a str,
    /// Which record, if any.
    pub entity_id: Option<&'a str>,
    /// The record before the change, as JSON.
    pub before_json: Option<&'a str>,
    /// The record after the change, as JSON.
    pub after_json: Option<&'a str>,
    /// Hash of the previous entry ([`GENESIS_HASH`] for the first).
    pub prev_hash: &'a str,
}

/// SHA-256 of an entry, as 64 lowercase hex characters (format v1).
///
/// The input is [`HASH_LABEL`] followed by each field in the order of
/// [`EntryFields`]. A field with a value is the byte `1`, its length as an
/// 8-byte big-endian number, then its UTF-8 bytes (numbers as decimal text).
/// A field with no value is the single byte `0`. The length prefixes make it
/// impossible to move text from one field to the next and keep the same hash.
pub fn entry_hash(fields: &EntryFields<'_>) -> String {
    let mut hasher = Sha256::new();
    hasher.update(HASH_LABEL);
    let id = fields.id.to_string();
    let user_id = fields.user_id.map(|id| id.to_string());
    for field in [
        Some(id.as_str()),
        Some(fields.occurred_at),
        user_id.as_deref(),
        Some(fields.action),
        Some(fields.entity_type),
        fields.entity_id,
        fields.before_json,
        fields.after_json,
        Some(fields.prev_hash),
    ] {
        match field {
            Some(text) => {
                hasher.update([1u8]);
                hasher.update((text.len() as u64).to_be_bytes());
                hasher.update(text.as_bytes());
            }
            None => hasher.update([0u8]),
        }
    }
    crate::lowercase_hex(&hasher.finalize())
}

/// A new audit entry, before the writer gives it an id, time and hashes.
///
/// ```
/// # use treasurer_storage::audit::NewAuditEntry;
/// let entry = NewAuditEntry::new("user.create", "user")
///     .by_user(1)
///     .entity_id("7")
///     .after(r#"{"username":"encoder1","role":"encoder"}"#);
/// # let _ = entry;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewAuditEntry<'a> {
    /// Who did it; `None` for system events such as first-run setup.
    pub user_id: Option<i64>,
    /// What was done: `module.verb`, lowercase letters, digits and `_`, for
    /// example `user.create` or `auth.login_failed`.
    pub action: &'a str,
    /// Kind of record affected: lowercase letters, digits and `_`, for
    /// example `user`.
    pub entity_type: &'a str,
    /// Which record, if any.
    pub entity_id: Option<&'a str>,
    /// The record before the change, as JSON. No secrets (module docs).
    pub before_json: Option<&'a str>,
    /// The record after the change, as JSON. No secrets (module docs).
    pub after_json: Option<&'a str>,
}

impl<'a> NewAuditEntry<'a> {
    /// A system entry (no user) with no record id and no values.
    pub fn new(action: &'a str, entity_type: &'a str) -> Self {
        Self {
            user_id: None,
            action,
            entity_type,
            entity_id: None,
            before_json: None,
            after_json: None,
        }
    }

    /// Sets the user who did it.
    #[must_use]
    pub fn by_user(self, user_id: i64) -> Self {
        Self {
            user_id: Some(user_id),
            ..self
        }
    }

    /// Sets the id of the record affected.
    #[must_use]
    pub fn entity_id(self, entity_id: &'a str) -> Self {
        Self {
            entity_id: Some(entity_id),
            ..self
        }
    }

    /// Sets the record's values before the change (JSON).
    #[must_use]
    pub fn before(self, json: &'a str) -> Self {
        Self {
            before_json: Some(json),
            ..self
        }
    }

    /// Sets the record's values after the change (JSON).
    #[must_use]
    pub fn after(self, json: &'a str) -> Self {
        Self {
            after_json: Some(json),
            ..self
        }
    }
}

/// An audit entry as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    /// Position in the chain: 1, 2, 3 …
    pub id: i64,
    /// UTC time, `YYYY-MM-DDTHH:MM:SSZ`.
    pub occurred_at: String,
    /// Who did it; `None` for system events.
    pub user_id: Option<i64>,
    /// What was done.
    pub action: String,
    /// Kind of record affected.
    pub entity_type: String,
    /// Which record, if any.
    pub entity_id: Option<String>,
    /// The record before the change, as JSON.
    pub before_json: Option<String>,
    /// The record after the change, as JSON.
    pub after_json: Option<String>,
    /// Hash of the previous entry.
    pub prev_hash: String,
    /// Hash of this entry.
    pub hash: String,
}

impl AuditRecord {
    /// The fields that go into this entry's hash.
    pub fn fields(&self) -> EntryFields<'_> {
        EntryFields {
            id: self.id,
            occurred_at: &self.occurred_at,
            user_id: self.user_id,
            action: &self.action,
            entity_type: &self.entity_type,
            entity_id: self.entity_id.as_deref(),
            before_json: self.before_json.as_deref(),
            after_json: self.after_json.as_deref(),
            prev_hash: &self.prev_hash,
        }
    }

    /// `true` if the stored hash matches the entry's contents.
    pub fn hash_matches(&self) -> bool {
        entry_hash(&self.fields()) == self.hash
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            occurred_at: row.get(1)?,
            user_id: row.get(2)?,
            action: row.get(3)?,
            entity_type: row.get(4)?,
            entity_id: row.get(5)?,
            before_json: row.get(6)?,
            after_json: row.get(7)?,
            prev_hash: row.get(8)?,
            hash: row.get(9)?,
        })
    }
}

const SELECT_ENTRY: &str = "SELECT id, occurred_at, user_id, action, entity_type, entity_id, \
     before_json, after_json, prev_hash, hash FROM audit_log";

/// A write transaction opened by [`crate::Database::write`]. Make the data
/// change through [`Self::connection`] and describe it with [`Self::record`];
/// both are committed together when the closure returns `Ok`, and both are
/// rolled back when it returns an error.
#[derive(Debug)]
pub struct AuditedTransaction<'c> {
    tx: Transaction<'c>,
    /// `true` only if the chain passed verification on this connection.
    chain_verified: bool,
}

impl<'c> AuditedTransaction<'c> {
    pub(crate) fn new(tx: Transaction<'c>, chain_verified: bool) -> Self {
        Self { tx, chain_verified }
    }

    pub(crate) fn commit(self) -> StorageResult<()> {
        Ok(self.tx.commit()?)
    }

    /// The connection inside the transaction, for the data change itself.
    pub fn connection(&self) -> &Connection {
        &self.tx
    }

    /// Appends an audit entry to the chain, in this transaction.
    ///
    /// Refuses invalid entries ([`StorageError::InvalidAuditEntry`]). Refuses
    /// to extend a chain ([`StorageError::AuditChainBroken`]) that has not
    /// passed [`crate::Database::verify_audit_chain`] on this connection, or
    /// whose newest entry or chain head no longer checks out.
    pub fn record(&self, entry: &NewAuditEntry<'_>) -> StorageResult<AuditRecord> {
        if !self.chain_verified {
            return Err(StorageError::AuditChainBroken);
        }
        validate(&self.tx, entry)?;
        let last = self
            .tx
            .query_row(
                &format!("{SELECT_ENTRY} ORDER BY id DESC LIMIT 1"),
                [],
                AuditRecord::from_row,
            )
            .optional()?;
        let head = read_chain_head(&self.tx)?;
        let (id, prev_hash) = match (&last, &head) {
            (None, None) => (1, GENESIS_HASH.to_string()),
            (Some(last), Some(head))
                if last.hash_matches() && *head == chain_head_value(last.id, &last.hash) =>
            {
                let id = last
                    .id
                    .checked_add(1)
                    .ok_or(StorageError::AuditChainBroken)?;
                (id, last.hash.clone())
            }
            _ => return Err(StorageError::AuditChainBroken),
        };
        let mut record = AuditRecord {
            id,
            occurred_at: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            user_id: entry.user_id,
            action: entry.action.to_string(),
            entity_type: entry.entity_type.to_string(),
            entity_id: entry.entity_id.map(str::to_string),
            before_json: entry.before_json.map(str::to_string),
            after_json: entry.after_json.map(str::to_string),
            prev_hash,
            hash: String::new(),
        };
        record.hash = entry_hash(&record.fields());
        self.tx.execute(
            "INSERT INTO audit_log (id, occurred_at, user_id, action, entity_type, entity_id, \
             before_json, after_json, prev_hash, hash) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                record.id,
                record.occurred_at,
                record.user_id,
                record.action,
                record.entity_type,
                record.entity_id,
                record.before_json,
                record.after_json,
                record.prev_hash,
                record.hash,
            ],
        )?;
        self.tx.execute(
            "INSERT INTO settings (key, value, updated_at, updated_by_user_id) \
             VALUES (?1, ?2, ?3, NULL) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value, \
             updated_at = excluded.updated_at, updated_by_user_id = NULL",
            (
                CHAIN_HEAD_SETTING,
                chain_head_value(record.id, &record.hash),
                &record.occurred_at,
            ),
        )?;
        Ok(record)
    }
}

/// The audit chain's state on an open database, kept for the app and for
/// later modules (for example the audit viewer in M1-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditChainStatus {
    /// Not verified since the database was opened. Nothing can be recorded.
    NotChecked,
    /// Verified with no problem.
    Intact {
        /// Number of entries checked.
        entries: u64,
    },
    /// Verification found a problem. Nothing more can be recorded until it
    /// is resolved (the app still opens and can be used to look at records).
    Broken(AuditChainProblem),
}

impl AuditChainStatus {
    /// `true` if the chain was verified and has no problem.
    pub fn is_intact(&self) -> bool {
        matches!(self, Self::Intact { .. })
    }
}

/// The first problem [`verify_chain`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditChainProblem {
    /// The entry where the problem was found, if it is about one entry.
    pub entry_id: Option<i64>,
    /// What is wrong.
    pub kind: AuditChainProblemKind,
}

/// What kind of problem [`verify_chain`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AuditChainProblemKind {
    /// The triggers that make the audit log append-only are missing.
    ProtectionMissing,
    /// An entry's id is not the next number: an entry before it is missing,
    /// or an entry was inserted with a made-up id.
    OutOfSequence {
        /// The id the entry should have had.
        expected_id: i64,
    },
    /// An entry's `prev_hash` does not match the entry before it: an entry
    /// was removed, inserted, reordered or edited.
    LinkBroken,
    /// An entry's contents do not match its hash: it was edited.
    ContentChanged,
    /// There are entries but no chain head.
    HeadMissing,
    /// The chain head does not match the newest entry: newer entries were
    /// deleted, an entry was added outside the app, or the head was edited.
    HeadMismatch,
}

impl AuditChainProblem {
    /// Plain-language description for the user and the technical log. It
    /// names entry numbers only, never record contents.
    pub fn description(&self) -> String {
        let at = |id: Option<i64>| id.map_or_else(String::new, |id| format!(" at entry {id}"));
        match self.kind {
            AuditChainProblemKind::ProtectionMissing => {
                "the protection that stops audit entries from being changed is missing".into()
            }
            AuditChainProblemKind::OutOfSequence { expected_id } => format!(
                "an entry is missing or was added outside the app{} (expected entry {expected_id})",
                at(self.entry_id)
            ),
            AuditChainProblemKind::LinkBroken => format!(
                "the link to the previous entry is broken{}",
                at(self.entry_id)
            ),
            AuditChainProblemKind::ContentChanged => {
                format!("an entry was changed{}", at(self.entry_id))
            }
            AuditChainProblemKind::HeadMissing => {
                "the record of the newest entry is missing".into()
            }
            AuditChainProblemKind::HeadMismatch => format!(
                "the newest entries were removed or added outside the app{}",
                at(self.entry_id)
            ),
        }
    }
}

/// Result of [`verify_chain`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditChainReport {
    /// Number of entries read.
    pub entries: u64,
    /// Time taken.
    pub duration: Duration,
    /// The first problem found, or `None` if the chain is intact.
    pub problem: Option<AuditChainProblem>,
}

impl AuditChainReport {
    /// The status this report gives the database.
    pub fn status(&self) -> AuditChainStatus {
        match &self.problem {
            None => AuditChainStatus::Intact {
                entries: self.entries,
            },
            Some(problem) => AuditChainStatus::Broken(problem.clone()),
        }
    }
}

/// Checks the whole audit log, in one consistent snapshot, and stops at the
/// first problem. Never writes. Entries are read one at a time, so memory use
/// does not grow with the log.
pub fn verify_chain(connection: &Connection) -> StorageResult<AuditChainReport> {
    let started = Instant::now();
    // A read transaction: every read below sees the same snapshot, even if
    // another connection writes meanwhile. Dropping it ends it.
    let snapshot = connection.unchecked_transaction()?;
    let (entries, problem) = find_problem(&snapshot)?;
    drop(snapshot);
    Ok(AuditChainReport {
        entries,
        duration: started.elapsed(),
        problem,
    })
}

fn find_problem(connection: &Connection) -> StorageResult<(u64, Option<AuditChainProblem>)> {
    let problem = |entry_id, kind| Some(AuditChainProblem { entry_id, kind });
    let triggers: i64 = connection.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type = 'trigger' \
         AND tbl_name = 'audit_log' AND name IN (?1, ?2)",
        [AUDIT_TRIGGERS[0], AUDIT_TRIGGERS[1]],
        |row| row.get(0),
    )?;
    if triggers != 2 {
        return Ok((0, problem(None, AuditChainProblemKind::ProtectionMissing)));
    }

    let mut entries: u64 = 0;
    let mut expected_id: i64 = 1;
    let mut prev_hash = GENESIS_HASH.to_string();
    let mut statement = connection.prepare(&format!("{SELECT_ENTRY} ORDER BY id"))?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let record = AuditRecord::from_row(row)?;
        entries += 1;
        let id = Some(record.id);
        if record.id != expected_id {
            let kind = AuditChainProblemKind::OutOfSequence { expected_id };
            return Ok((entries, problem(id, kind)));
        }
        if record.prev_hash != prev_hash {
            return Ok((entries, problem(id, AuditChainProblemKind::LinkBroken)));
        }
        if !record.hash_matches() {
            return Ok((entries, problem(id, AuditChainProblemKind::ContentChanged)));
        }
        prev_hash = record.hash;
        expected_id = expected_id.saturating_add(1);
    }

    let last_id = expected_id - 1;
    let head = read_chain_head(connection)?;
    let head_problem = match head {
        None if entries == 0 => None,
        None => problem(Some(last_id), AuditChainProblemKind::HeadMissing),
        Some(head) if entries > 0 && head == chain_head_value(last_id, &prev_hash) => None,
        Some(_) => problem(
            (entries > 0).then_some(last_id),
            AuditChainProblemKind::HeadMismatch,
        ),
    };
    Ok((entries, head_problem))
}

fn chain_head_value(id: i64, hash: &str) -> String {
    format!("{id}:{hash}")
}

fn read_chain_head(connection: &Connection) -> StorageResult<Option<String>> {
    Ok(connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [CHAIN_HEAD_SETTING],
            |row| row.get(0),
        )
        .optional()?)
}

/// Field names refused in before and after JSON, because they look like
/// secrets. Matched against lowercase names: a name containing any of
/// these is refused.
const SECRET_NAME_PARTS: [&str; 5] = ["password", "passphrase", "recovery_code", "token", "secret"];

/// Field names refused exactly (lowercase), for keys whose plain name is
/// also used for harmless things (such as a settings key).
const SECRET_NAMES: [&str; 5] = [
    "encryption_key",
    "database_key",
    "db_key",
    "key_hex",
    "private_key",
];

fn validate(connection: &Connection, entry: &NewAuditEntry<'_>) -> StorageResult<()> {
    let invalid = |reason| Err(StorageError::InvalidAuditEntry { reason });
    let is_word = |text: &str| {
        text.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    match entry.action.split_once('.') {
        Some((module, verb)) if is_word(module) && is_word(verb) => {}
        _ => return invalid("the action must look like module.verb"),
    }
    if !is_word(entry.entity_type) {
        return invalid("the record type must be a lowercase word");
    }
    if entry.entity_id.is_some_and(|id| id.trim().is_empty()) {
        return invalid("the record id is empty");
    }
    for json in [entry.before_json, entry.after_json].into_iter().flatten() {
        let valid: bool =
            connection.query_row("SELECT json_valid(?1)", [json], |row| row.get(0))?;
        if !valid {
            return invalid("the before or after values are not valid JSON");
        }
        let mut names = connection
            .prepare_cached("SELECT key FROM json_tree(?1) WHERE typeof(key) = 'text'")?;
        let mut rows = names.query([json])?;
        while let Some(row) = rows.next()? {
            let name = row.get::<_, String>(0)?.to_ascii_lowercase();
            if SECRET_NAME_PARTS.iter().any(|part| name.contains(part))
                || SECRET_NAMES.contains(&name.as_str())
            {
                return invalid("the before or after values contain a secret field");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_entry() -> EntryFields<'static> {
        EntryFields {
            id: 1,
            occurred_at: "2026-01-05T01:00:00Z",
            user_id: None,
            action: "system.setup_started",
            entity_type: "barangay_profile",
            entity_id: None,
            before_json: None,
            after_json: Some(r#"{"barangay_name":"Barangay Sample"}"#),
            prev_hash: GENESIS_HASH,
        }
    }

    /// Pinned values: if these change, every existing audit log would fail
    /// verification. Changing the format needs a new decision (0004).
    #[test]
    fn hash_format_v1_is_pinned() {
        assert_eq!(entry_hash(&first_entry()), PINNED_FIRST);
        let second = EntryFields {
            id: 2,
            occurred_at: "2026-01-05T01:02:03Z",
            user_id: Some(7),
            action: "user.create",
            entity_type: "user",
            entity_id: Some("7"),
            before_json: None,
            after_json: Some(r#"{"username":"encoder1","role":"encoder"}"#),
            prev_hash: PINNED_FIRST,
        };
        assert_eq!(entry_hash(&second), PINNED_SECOND);
    }

    const PINNED_FIRST: &str = "c53770deb8397d5535f5af8cb29197247211f661ea9b72fc0790100be2c75168";
    const PINNED_SECOND: &str = "e4e1ab5835de0f6762df2f6d4d2ff34d6b1b005de7a404e59e22d6a068c420f0";

    #[test]
    fn every_field_changes_the_hash() {
        let base = first_entry();
        let original = entry_hash(&base);
        let variants = [
            EntryFields { id: 2, ..base },
            EntryFields {
                occurred_at: "2026-01-05T01:00:01Z",
                ..base
            },
            EntryFields {
                user_id: Some(1),
                ..base
            },
            EntryFields {
                action: "system.setup_finished",
                ..base
            },
            EntryFields {
                entity_type: "settings",
                ..base
            },
            EntryFields {
                entity_id: Some("1"),
                ..base
            },
            EntryFields {
                before_json: Some("{}"),
                ..base
            },
            EntryFields {
                after_json: Some(r#"{"barangay_name":"Barangay Sampel"}"#),
                ..base
            },
            EntryFields {
                prev_hash: "1111111111111111111111111111111111111111111111111111111111111111",
                ..base
            },
        ];
        for variant in variants {
            assert_ne!(entry_hash(&variant), original, "{variant:?}");
        }
    }

    #[test]
    fn empty_text_and_no_value_differ() {
        let base = first_entry();
        assert_ne!(
            entry_hash(&EntryFields {
                entity_id: None,
                ..base
            }),
            entry_hash(&EntryFields {
                entity_id: Some(""),
                ..base
            })
        );
    }

    #[test]
    fn text_cannot_move_between_fields() {
        let base = first_entry();
        let a = EntryFields {
            action: "user.create",
            entity_type: "user",
            ..base
        };
        let b = EntryFields {
            action: "user.createuser",
            entity_type: "",
            ..base
        };
        assert_ne!(entry_hash(&a), entry_hash(&b));
    }

    #[test]
    fn hash_is_64_lowercase_hex() {
        let hash = entry_hash(&first_entry());
        assert_eq!(hash.len(), 64);
        assert!(
            hash.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert_eq!(GENESIS_HASH.len(), 64);
    }
}
