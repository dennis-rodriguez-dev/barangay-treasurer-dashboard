//! Editable settings (M1-10, decision 0010).
//!
//! Only the keys in [`SettingKey`] can be read or written here. Every other
//! `settings` row, such as the audit service's reserved `audit.chain_head`
//! (decision 0004), is out of reach of this module. Every save needs
//! [`Permission::SettingsManage`], checked here as well as by the command
//! guard, and writes one `settings.update` audit entry per changed key,
//! with the value before and after, in the same transaction.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::{Permission, SettingKey};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::StorageResult;
use crate::json::JsonObject;
use crate::users::{Actor, utc_text};

/// The stored value of an editable setting, if any (not validated).
fn stored_value(connection: &Connection, setting: SettingKey) -> StorageResult<Option<String>> {
    Ok(connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [setting.key()],
            |row| row.get(0),
        )
        .optional()?)
}

/// The value in effect for `setting`: the stored one if valid, otherwise
/// the default.
pub fn setting_value(connection: &Connection, setting: SettingKey) -> StorageResult<String> {
    Ok(setting.effective_value(stored_value(connection, setting)?.as_deref()))
}

/// The value in effect for every editable setting.
pub fn setting_values(connection: &Connection) -> StorageResult<BTreeMap<SettingKey, String>> {
    SettingKey::ALL
        .into_iter()
        .map(|setting| Ok((setting, setting_value(connection, setting)?)))
        .collect()
}

/// Saves settings. Every value is checked first; if any is invalid,
/// nothing is saved. Keys whose value does not change are skipped. Returns
/// how many settings changed.
///
/// # Errors
/// [`StorageError::PermissionDenied`](crate::StorageError::PermissionDenied)
/// without `settings.manage`; a rule error for the first invalid value;
/// [`StorageError::AuditChainBroken`](crate::StorageError::AuditChainBroken)
/// while the audit log failed its check.
pub fn save_settings(
    database: &mut Database,
    actor: &Actor,
    changes: &[(SettingKey, &str)],
    now: DateTime<Utc>,
) -> StorageResult<usize> {
    actor.require(Permission::SettingsManage)?;
    let checked = changes
        .iter()
        .map(|(setting, value)| Ok((*setting, setting.validate(value)?)))
        .collect::<StorageResult<Vec<_>>>()?;
    database.write(|tx| {
        let c = tx.connection();
        let now = utc_text(now);
        let mut saved = 0;
        for (setting, value) in &checked {
            let stored = stored_value(c, *setting)?;
            let unchanged = match stored.as_deref() {
                Some(stored) => stored == value,
                // Saving the default when nothing is stored changes nothing.
                None => setting.default_value() == *value,
            };
            if unchanged {
                continue;
            }
            c.execute(
                "INSERT INTO settings (key, value, updated_at, updated_by_user_id) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value, \
                 updated_at = excluded.updated_at, updated_by_user_id = excluded.updated_by_user_id",
                (setting.key(), value, &now, actor.user_id),
            )?;
            let before = JsonObject::new()
                .optional_string("value", stored.as_deref())
                .finish();
            let after = JsonObject::new().string("value", value).finish();
            tx.record(
                &NewAuditEntry::new("settings.update", "setting")
                    .by_user(actor.user_id)
                    .entity_id(setting.key())
                    .before(&before)
                    .after(&after),
            )?;
            saved += 1;
        }
        Ok(saved)
    })
}
