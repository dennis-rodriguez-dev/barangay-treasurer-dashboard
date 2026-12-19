//! The barangay profile, signatories and editable settings (M1-10, decision
//! 0010): audited saves with before and after values of the changed fields
//! only, the Administrator-only permission, the allow-list, and the
//! auto-lock time applying from the next sign-in. Synthetic data,
//! temporary folders, in-memory key.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use chrono::Utc;
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{BarangayDetails, CoreError, Role, SettingKey, Signatories};
use treasurer_storage::profile::{get_profile, save_barangay_details, save_signatories};
use treasurer_storage::settings::{save_settings, setting_value, setting_values};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser,
    SAFETY_COPY_FOLDER, StorageError,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-pass-1";

struct Setup {
    _dir: TempDir,
    db: Database,
    admin: Actor,
    treasurer: Actor,
}

fn setup() -> Setup {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let mut db = Database::open_or_create(&dir.path().join(DATABASE_FILE_NAME), &keys)
        .unwrap()
        .database;
    Migrator::shipped()
        .run(&mut db, &dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    let admin = create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", PASSWORD)
        .unwrap()
        .user
        .id;
    let admin = Actor {
        user_id: admin,
        role: Role::Administrator,
    };
    let treasurer = create_user(
        &mut db,
        &HASHER,
        &admin,
        &NewUser {
            username: "treasurer",
            full_name: "Synthetic Treasurer",
            role: Role::Treasurer,
            password: PASSWORD,
        },
    )
    .unwrap()
    .user
    .id;
    Setup {
        _dir: dir,
        db,
        admin,
        treasurer: Actor {
            user_id: treasurer,
            role: Role::Treasurer,
        },
    }
}

fn details() -> BarangayDetails {
    BarangayDetails {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Sample City".into(),
        province: "Sample Province".into(),
        region: "Region Sample".into(),
        address: "Synthetic Hall, Sample Street".into(),
        contact: "0900 000 0000".into(),
    }
}

/// Audit entries after `after_id`: action, entity id, before, after.
type Entry = (String, Option<String>, Option<String>, Option<String>);

fn entries_after(db: &Database, after_id: i64) -> Vec<Entry> {
    let mut st = db
        .connection()
        .prepare(
            "SELECT action, entity_id, before_json, after_json FROM audit_log \
             WHERE id > ?1 ORDER BY id",
        )
        .unwrap();
    st.query_map([after_id], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn last_id(db: &Database) -> i64 {
    db.connection()
        .query_row("SELECT coalesce(max(id), 0) FROM audit_log", [], |r| {
            r.get(0)
        })
        .unwrap()
}

fn json(text: &Option<String>) -> serde_json::Value {
    serde_json::from_str(text.as_deref().unwrap()).unwrap()
}

fn assert_chain_intact(db: &mut Database) {
    assert!(db.verify_audit_chain().unwrap().status().is_intact());
}

// ----- Barangay profile ----------------------------------------------------------

#[test]
fn the_first_save_creates_the_profile_and_is_audited() {
    let mut s = setup();
    assert_eq!(get_profile(s.db.connection()).unwrap(), None);
    let start = last_id(&s.db);
    assert!(save_barangay_details(&mut s.db, &s.admin, &details(), Utc::now()).unwrap());

    let profile = get_profile(s.db.connection()).unwrap().unwrap();
    assert_eq!(profile.details, details());
    assert_eq!(profile.signatories, Signatories::default());

    let entries = entries_after(&s.db, start);
    assert_eq!(entries.len(), 1);
    let (action, id, before, after) = &entries[0];
    assert_eq!(action, "barangay_profile.create");
    assert_eq!(id.as_deref(), Some("1"));
    assert_eq!(before, &None);
    let after = json(after);
    assert_eq!(after["barangay_name"], "Barangay Synthetic");
    assert_eq!(after["region"], "Region Sample");
    assert_chain_intact(&mut s.db);
}

#[test]
fn an_update_audits_only_the_changed_fields_before_and_after() {
    let mut s = setup();
    save_barangay_details(&mut s.db, &s.admin, &details(), Utc::now()).unwrap();
    let start = last_id(&s.db);
    let mut changed = details();
    changed.barangay_name = "  Barangay Synthetic Norte  ".into();
    changed.contact = String::new();
    assert!(save_barangay_details(&mut s.db, &s.admin, &changed, Utc::now()).unwrap());

    let entries = entries_after(&s.db, start);
    assert_eq!(entries.len(), 1);
    let (action, _, before, after) = &entries[0];
    assert_eq!(action, "barangay_profile.update");
    let (before, after) = (json(before), json(after));
    assert_eq!(
        before,
        serde_json::json!({"barangay_name": "Barangay Synthetic", "contact": "0900 000 0000"})
    );
    // Values are stored trimmed.
    assert_eq!(
        after,
        serde_json::json!({"barangay_name": "Barangay Synthetic Norte", "contact": ""})
    );
    let profile = get_profile(s.db.connection()).unwrap().unwrap();
    assert_eq!(profile.details.barangay_name, "Barangay Synthetic Norte");
    assert_chain_intact(&mut s.db);
}

#[test]
fn a_save_that_changes_nothing_writes_nothing() {
    let mut s = setup();
    save_barangay_details(&mut s.db, &s.admin, &details(), Utc::now()).unwrap();
    let start = last_id(&s.db);
    let mut same = details();
    same.province = " Sample Province ".into();
    assert!(!save_barangay_details(&mut s.db, &s.admin, &same, Utc::now()).unwrap());
    assert!(!save_signatories(&mut s.db, &s.admin, &Signatories::default(), Utc::now()).unwrap());
    assert!(entries_after(&s.db, start).is_empty());
}

#[test]
fn required_fields_are_checked_and_nothing_is_saved() {
    let mut s = setup();
    let start = last_id(&s.db);
    let mut missing = details();
    missing.municipality = "  ".into();
    let error = save_barangay_details(&mut s.db, &s.admin, &missing, Utc::now()).unwrap_err();
    assert!(matches!(
        error,
        StorageError::Rule(CoreError::InvalidProfileField {
            field: "city or municipality",
            ..
        })
    ));
    assert_eq!(
        error.to_string(),
        "The city or municipality is not valid: it is required."
    );
    assert_eq!(get_profile(s.db.connection()).unwrap(), None);
    assert!(entries_after(&s.db, start).is_empty());
}

#[test]
fn signatories_need_the_profile_and_audit_their_changes() {
    let mut s = setup();
    let names = Signatories {
        punong_barangay_name: "Juan Synthetic".into(),
        treasurer_name: "Maria Sample".into(),
    };
    assert!(matches!(
        save_signatories(&mut s.db, &s.admin, &names, Utc::now()),
        Err(StorageError::ProfileMissing)
    ));
    save_barangay_details(&mut s.db, &s.admin, &details(), Utc::now()).unwrap();
    let start = last_id(&s.db);
    assert!(save_signatories(&mut s.db, &s.admin, &names, Utc::now()).unwrap());
    let entries = entries_after(&s.db, start);
    assert_eq!(entries.len(), 1);
    let (action, _, before, after) = &entries[0];
    assert_eq!(action, "barangay_profile.update");
    assert_eq!(
        json(before),
        serde_json::json!({"punong_barangay_name": "", "treasurer_name": ""})
    );
    assert_eq!(
        json(after),
        serde_json::json!({"punong_barangay_name": "Juan Synthetic", "treasurer_name": "Maria Sample"})
    );
    assert_eq!(
        get_profile(s.db.connection()).unwrap().unwrap().signatories,
        names
    );
    assert_chain_intact(&mut s.db);
}

#[test]
fn only_settings_manage_may_save_the_profile_or_settings() {
    let mut s = setup();
    let start = last_id(&s.db);
    for role in [Role::Treasurer, Role::Encoder, Role::Viewer] {
        let actor = Actor {
            user_id: s.treasurer.user_id,
            role,
        };
        assert!(matches!(
            save_barangay_details(&mut s.db, &actor, &details(), Utc::now()),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            save_signatories(&mut s.db, &actor, &Signatories::default(), Utc::now()),
            Err(StorageError::PermissionDenied)
        ));
        assert!(matches!(
            save_settings(
                &mut s.db,
                &actor,
                &[(SettingKey::AutoLockMinutes, "15")],
                Utc::now()
            ),
            Err(StorageError::PermissionDenied)
        ));
    }
    assert!(entries_after(&s.db, start).is_empty());
    assert_eq!(get_profile(s.db.connection()).unwrap(), None);
}

// ----- Settings ---------------------------------------------------------------------

#[test]
fn each_changed_setting_is_audited_with_its_before_and_after_value() {
    let mut s = setup();
    let start = last_id(&s.db);
    let saved = save_settings(
        &mut s.db,
        &s.admin,
        &[
            (SettingKey::AutoLockMinutes, " 15 "),
            (SettingKey::TextSize, "larger"),
            // The default, with nothing stored: no change.
            (SettingKey::RcdSerialDigits, "4"),
        ],
        Utc::now(),
    )
    .unwrap();
    assert_eq!(saved, 2);
    let entries = entries_after(&s.db, start);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].0, "settings.update");
    assert_eq!(entries[0].1.as_deref(), Some("security.auto_lock_minutes"));
    assert_eq!(json(&entries[0].2), serde_json::json!({"value": null}));
    assert_eq!(json(&entries[0].3), serde_json::json!({"value": "15"}));
    assert_eq!(entries[1].1.as_deref(), Some("display.text_size"));
    assert_eq!(json(&entries[1].3), serde_json::json!({"value": "larger"}));

    // Changing it again records the stored value as "before".
    let start = last_id(&s.db);
    save_settings(
        &mut s.db,
        &s.admin,
        &[(SettingKey::AutoLockMinutes, "20")],
        Utc::now(),
    )
    .unwrap();
    let entries = entries_after(&s.db, start);
    assert_eq!(json(&entries[0].2), serde_json::json!({"value": "15"}));
    assert_eq!(json(&entries[0].3), serde_json::json!({"value": "20"}));

    // Saving the same value again writes nothing.
    let start = last_id(&s.db);
    let saved = save_settings(
        &mut s.db,
        &s.admin,
        &[(SettingKey::AutoLockMinutes, "20")],
        Utc::now(),
    )
    .unwrap();
    assert_eq!(saved, 0);
    assert!(entries_after(&s.db, start).is_empty());

    let values = setting_values(s.db.connection()).unwrap();
    assert_eq!(values[&SettingKey::AutoLockMinutes], "20");
    assert_eq!(values[&SettingKey::TextSize], "larger");
    assert_eq!(values[&SettingKey::DvNumberPattern], "{YYYY}-{MM}-{SERIAL}");
    // The settings row records who saved it.
    let by: i64 =
        s.db.connection()
            .query_row(
                "SELECT updated_by_user_id FROM settings WHERE key = 'security.auto_lock_minutes'",
                [],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(by, s.admin.user_id);
    assert_chain_intact(&mut s.db);
}

#[test]
fn one_invalid_value_saves_nothing() {
    let mut s = setup();
    let start = last_id(&s.db);
    let error = save_settings(
        &mut s.db,
        &s.admin,
        &[
            (SettingKey::TextSize, "larger"),
            (SettingKey::RcdNumberPattern, "{MM}-{SERIAL}"),
        ],
        Utc::now(),
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "The RCD number pattern is not valid: include {YYYY} exactly once."
    );
    assert!(entries_after(&s.db, start).is_empty());
    assert_eq!(
        setting_value(s.db.connection(), SettingKey::TextSize).unwrap(),
        "normal"
    );
}

#[test]
fn settings_never_touch_the_audit_chain_head() {
    let mut s = setup();
    save_settings(
        &mut s.db,
        &s.admin,
        &[(SettingKey::AutoLockMinutes, "30")],
        Utc::now(),
    )
    .unwrap();
    // The reserved key is not an editable setting, so it is not listed.
    let values = setting_values(s.db.connection()).unwrap();
    assert_eq!(values.len(), SettingKey::ALL.len());
    assert!(values.keys().all(|key| !key.key().starts_with("audit.")));
    // The audit service still owns its head, which names the newest entry.
    let (head, newest): (String, String) =
        s.db.connection()
            .query_row(
                "SELECT (SELECT value FROM settings WHERE key = 'audit.chain_head'), \
             (SELECT id || ':' || hash FROM audit_log ORDER BY id DESC LIMIT 1)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert_eq!(head, newest);
    assert_chain_intact(&mut s.db);
}

#[test]
fn a_damaged_stored_value_reads_as_the_default() {
    let s = setup();
    s.db.connection()
        .execute(
            "INSERT INTO settings (key, value, updated_at) \
             VALUES ('security.auto_lock_minutes', '0', '2026-12-19T00:00:00Z')",
            [],
        )
        .unwrap();
    assert_eq!(
        setting_value(s.db.connection(), SettingKey::AutoLockMinutes).unwrap(),
        "10"
    );
}

#[test]
fn a_new_auto_lock_time_applies_from_the_next_sign_in() {
    let mut s = setup();
    let mut auth = Authenticator::new(HASHER);
    let now = Moment::now();
    let open = auth.login(&mut s.db, "admin", PASSWORD, now).unwrap();
    assert_eq!(open.idle_timer().timeout(), Duration::from_secs(10 * 60));
    save_settings(
        &mut s.db,
        &s.admin,
        &[(SettingKey::AutoLockMinutes, "15")],
        Utc::now(),
    )
    .unwrap();
    // The session that was open keeps its time.
    assert_eq!(open.idle_timer().timeout(), Duration::from_secs(10 * 60));
    let next = auth.login(&mut s.db, "admin", PASSWORD, now).unwrap();
    assert_eq!(next.idle_timer().timeout(), Duration::from_secs(15 * 60));
}

#[test]
fn nothing_is_saved_while_the_audit_log_is_broken() {
    let mut s = setup();
    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!s.db.verify_audit_chain().unwrap().status().is_intact());
    assert!(matches!(
        save_barangay_details(&mut s.db, &s.admin, &details(), Utc::now()),
        Err(StorageError::AuditChainBroken)
    ));
    assert!(matches!(
        save_settings(
            &mut s.db,
            &s.admin,
            &[(SettingKey::TextSize, "larger")],
            Utc::now()
        ),
        Err(StorageError::AuditChainBroken)
    ));
    assert_eq!(get_profile(s.db.connection()).unwrap(), None);
    assert_eq!(
        setting_value(s.db.connection(), SettingKey::TextSize).unwrap(),
        "normal"
    );
}
