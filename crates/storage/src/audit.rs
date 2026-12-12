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

use sha2::{Digest, Sha256};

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
