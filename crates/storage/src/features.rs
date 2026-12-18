//! Local feature switches and the entitlements the command guard uses
//! (M1-07, decision 0007).
//!
//! The license decides which features are licensed; the `feature_config`
//! table holds the local on or off switch for optional features only. A
//! switch can never turn on a feature the license lacks, and core and
//! platform features cannot be switched. Unknown keys and keys of features
//! that are not switchable are ignored when reading, so editing the table
//! outside the app cannot grant anything.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::{Entitlements, Feature, Permission};

use crate::audit::NewAuditEntry;
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::users::{Actor, utc_text};

/// The licensed entitlements with the stored local switches applied.
pub fn load_entitlements(
    connection: &Connection,
    licensed: &Entitlements,
) -> StorageResult<Entitlements> {
    let mut statement = connection.prepare("SELECT feature_key, enabled FROM feature_config")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
    })?;
    let mut entitlements = licensed.clone();
    for row in rows {
        let (key, enabled) = row?;
        if let Some(feature) = Feature::from_key(&key) {
            // `switch` ignores features that are not optional or licensed.
            entitlements.switch(feature, enabled);
        }
    }
    Ok(entitlements)
}

/// Turns an optional feature on or off. Needs [`Permission::SettingsManage`].
/// Refused for core and platform features, and for a feature the license
/// lacks. Audited as `features.enable` or `features.disable` with the
/// before and after state. Does nothing if the feature is already in that
/// state.
pub fn set_feature_enabled(
    database: &mut Database,
    actor: &Actor,
    licensed: &Entitlements,
    feature: Feature,
    enabled: bool,
    now: DateTime<Utc>,
) -> StorageResult<()> {
    actor.require(Permission::SettingsManage)?;
    if !feature.is_switchable() {
        return Err(StorageError::FeatureNotSwitchable);
    }
    if !licensed.is_licensed(feature) {
        return Err(StorageError::FeatureNotLicensed);
    }
    let stored: Option<bool> = database
        .connection()
        .query_row(
            "SELECT enabled FROM feature_config WHERE feature_key = ?1",
            [feature.key()],
            |row| row.get(0),
        )
        .optional()?;
    // Without a stored switch, the default applies (off, unless the app
    // was started with every feature on).
    let before = stored.unwrap_or_else(|| licensed.is_enabled(feature));
    if before == enabled {
        return Ok(());
    }
    let action = if enabled {
        "features.enable"
    } else {
        "features.disable"
    };
    database.write(|tx| {
        tx.connection().execute(
            "INSERT INTO feature_config (feature_key, enabled, updated_at, updated_by_user_id) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (feature_key) DO UPDATE SET enabled = excluded.enabled, \
             updated_at = excluded.updated_at, updated_by_user_id = excluded.updated_by_user_id",
            (feature.key(), enabled, utc_text(now), actor.user_id),
        )?;
        tx.record(
            &NewAuditEntry::new(action, "feature")
                .by_user(actor.user_id)
                .entity_id(feature.key())
                .before(enabled_json(before))
                .after(enabled_json(enabled)),
        )?;
        Ok(())
    })
}

fn enabled_json(enabled: bool) -> &'static str {
    if enabled {
        r#"{"enabled":true}"#
    } else {
        r#"{"enabled":false}"#
    }
}
