//! The barangay profile and its signatories (M1-10, decision 0010).
//!
//! One row, `barangay_profile` (`id = 1`). The first save of the profile
//! creates it; until then the header shows "Barangay profile not set up".
//! Every save needs [`Permission::SettingsManage`] (system configuration,
//! decision 0006), checked here as well as by the command guard, and is
//! audited in the same transaction with the before and after values of
//! the changed fields only. A save that changes nothing writes nothing.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use treasurer_core::{BarangayDetails, Permission, Signatories};

use crate::audit::{AuditedTransaction, NewAuditEntry};
use crate::database::Database;
use crate::error::{StorageError, StorageResult};
use crate::json::JsonObject;
use crate::users::{Actor, utc_text};

/// The stored profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarangayProfile {
    /// Name and location.
    pub details: BarangayDetails,
    /// The two signatories.
    pub signatories: Signatories,
}

/// The profile, or `None` until it is first saved.
pub fn get_profile(connection: &Connection) -> StorageResult<Option<BarangayProfile>> {
    Ok(connection
        .query_row(
            "SELECT barangay_name, municipality, province, region, address, contact, \
             punong_barangay_name, treasurer_name FROM barangay_profile WHERE id = 1",
            [],
            |row| {
                Ok(BarangayProfile {
                    details: BarangayDetails {
                        barangay_name: row.get(0)?,
                        municipality: row.get(1)?,
                        province: row.get(2)?,
                        region: row.get(3)?,
                        address: row.get(4)?,
                        contact: row.get(5)?,
                    },
                    signatories: Signatories {
                        punong_barangay_name: row.get(6)?,
                        treasurer_name: row.get(7)?,
                    },
                })
            },
        )
        .optional()?)
}

/// The names a report shows and is certified with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrintedNames {
    /// The barangay's name.
    pub barangay_name: String,
    /// City or municipality.
    pub municipality: String,
    /// Province.
    pub province: String,
    /// The Treasurer who certifies it.
    pub treasurer_name: String,
}

/// The names in the profile now, and what is missing for a report to keep
/// them.
pub(crate) fn printed_names(
    connection: &Connection,
) -> StorageResult<(PrintedNames, Option<String>)> {
    let names = get_profile(connection)?
        .map(|profile| PrintedNames {
            barangay_name: profile.details.barangay_name,
            municipality: profile.details.municipality,
            province: profile.details.province,
            treasurer_name: profile.signatories.treasurer_name,
        })
        .unwrap_or_default();
    let missing = if names.barangay_name.trim().is_empty() {
        Some(
            "The barangay profile is not set up. Ask the Administrator to fill it in under Settings",
        )
    } else if names.treasurer_name.trim().is_empty() {
        Some(
            "The Treasurer's name is blank. Ask the Administrator to add it under Settings, Signatories",
        )
    } else {
        None
    };
    Ok((names, missing.map(str::to_owned)))
}

/// Saves the barangay's name and location. Creates the profile if it does
/// not exist yet (audited as `barangay_profile.create`), otherwise updates
/// the changed fields (`barangay_profile.update`). Returns `true` if
/// anything changed.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `settings.manage`; a rule
/// error for an invalid field; [`StorageError::AuditChainBroken`] while the
/// audit log failed its check.
pub fn save_barangay_details(
    database: &mut Database,
    actor: &Actor,
    details: &BarangayDetails,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::SettingsManage)?;
    let details = details.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        let now = utc_text(now);
        let Some(current) = get_profile(c)? else {
            insert_profile(tx, Some(actor.user_id), &details, &now)?;
            return Ok(true);
        };
        let changes = changed(detail_fields(&current.details), detail_fields(&details));
        if changes.is_empty() {
            return Ok(false);
        }
        c.execute(
            "UPDATE barangay_profile SET barangay_name = ?1, municipality = ?2, province = ?3, \
             region = ?4, address = ?5, contact = ?6, updated_at = ?7 WHERE id = 1",
            (
                &details.barangay_name,
                &details.municipality,
                &details.province,
                &details.region,
                &details.address,
                &details.contact,
                &now,
            ),
        )?;
        record_update(tx, actor, &changes)?;
        Ok(true)
    })
}

/// Creates the profile row and records `barangay_profile.create`, inside an
/// open write. Used by the first save and by first-run setup (M1-14).
/// `details` must already be validated.
pub(crate) fn insert_profile(
    tx: &AuditedTransaction<'_>,
    by_user: Option<i64>,
    details: &BarangayDetails,
    now: &str,
) -> StorageResult<()> {
    tx.connection().execute(
        "INSERT INTO barangay_profile (id, barangay_name, municipality, province, region, \
         address, contact, created_at, updated_at) \
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        (
            &details.barangay_name,
            &details.municipality,
            &details.province,
            &details.region,
            &details.address,
            &details.contact,
            now,
        ),
    )?;
    let after = detail_fields(details)
        .into_iter()
        .fold(JsonObject::new(), |json, (name, value)| {
            json.string(name, value)
        })
        .finish();
    let mut entry = NewAuditEntry::new("barangay_profile.create", "barangay_profile")
        .entity_id("1")
        .after(&after);
    if let Some(by_user) = by_user {
        entry = entry.by_user(by_user);
    }
    tx.record(&entry)?;
    Ok(())
}

/// Saves the two signatories. The profile must exist first. Audited as
/// `barangay_profile.update` with the changed names only. Returns `true`
/// if anything changed.
///
/// # Errors
/// [`StorageError::PermissionDenied`] without `settings.manage`;
/// [`StorageError::ProfileMissing`] before the profile is saved; a rule
/// error for an invalid name.
pub fn save_signatories(
    database: &mut Database,
    actor: &Actor,
    signatories: &Signatories,
    now: DateTime<Utc>,
) -> StorageResult<bool> {
    actor.require(Permission::SettingsManage)?;
    let signatories = signatories.validated()?;
    database.write(|tx| {
        let c = tx.connection();
        let current = get_profile(c)?.ok_or(StorageError::ProfileMissing)?;
        let changes = changed(
            signatory_fields(&current.signatories),
            signatory_fields(&signatories),
        );
        if changes.is_empty() {
            return Ok(false);
        }
        c.execute(
            "UPDATE barangay_profile SET punong_barangay_name = ?1, treasurer_name = ?2, \
             updated_at = ?3 WHERE id = 1",
            (
                &signatories.punong_barangay_name,
                &signatories.treasurer_name,
                utc_text(now),
            ),
        )?;
        record_update(tx, actor, &changes)?;
        Ok(true)
    })
}

type Fields<'a> = Vec<(&'static str, &'a str)>;

fn detail_fields(details: &BarangayDetails) -> Fields<'_> {
    vec![
        ("barangay_name", details.barangay_name.as_str()),
        ("municipality", details.municipality.as_str()),
        ("province", details.province.as_str()),
        ("region", details.region.as_str()),
        ("address", details.address.as_str()),
        ("contact", details.contact.as_str()),
    ]
}

fn signatory_fields(signatories: &Signatories) -> Fields<'_> {
    vec![
        (
            "punong_barangay_name",
            signatories.punong_barangay_name.as_str(),
        ),
        ("treasurer_name", signatories.treasurer_name.as_str()),
    ]
}

/// The fields whose value differs: name, before, after.
fn changed<'a>(before: Fields<'a>, after: Fields<'a>) -> Vec<(&'static str, &'a str, &'a str)> {
    before
        .into_iter()
        .zip(after)
        .filter(|((_, old), (_, new))| old != new)
        .map(|((name, old), (_, new))| (name, old, new))
        .collect()
}

fn record_update(
    tx: &crate::audit::AuditedTransaction<'_>,
    actor: &Actor,
    changes: &[(&'static str, &str, &str)],
) -> StorageResult<()> {
    let (before, after) = changes.iter().fold(
        (JsonObject::new(), JsonObject::new()),
        |(before, after), (name, old, new)| (before.string(name, old), after.string(name, new)),
    );
    tx.record(
        &NewAuditEntry::new("barangay_profile.update", "barangay_profile")
            .by_user(actor.user_id)
            .entity_id("1")
            .before(&before.finish())
            .after(&after.finish()),
    )?;
    Ok(())
}
