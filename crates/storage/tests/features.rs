//! Local feature switches and entitlements (M1-07). Synthetic data,
//! temporary folders and an in-memory key.

#![allow(clippy::unwrap_used)]

use chrono::Utc;
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::features::VERSION_1_FEATURES;
use treasurer_core::{Edition, Entitlements, Feature, Role};
use treasurer_storage::features::{load_entitlements, set_feature_enabled};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser, SAFETY_COPY_FOLDER,
    StorageError,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);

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
    let admin =
        create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", "synthetic-pw").unwrap();
    let admin = Actor {
        user_id: admin.user.id,
        role: Role::Administrator,
    };
    let treasurer = create_user(
        &mut db,
        &HASHER,
        &admin,
        &NewUser {
            username: "treasurer",
            full_name: "Tess Treasurer",
            role: Role::Treasurer,
            password: "synthetic-pw",
        },
    )
    .unwrap();
    let treasurer = Actor {
        user_id: treasurer.user.id,
        role: Role::Treasurer,
    };
    Setup {
        _dir: dir,
        db,
        admin,
        treasurer,
    }
}

fn standard() -> Entitlements {
    Entitlements::for_edition(Edition::Standard)
}

fn audit_rows(db: &Database, action: &str) -> Vec<(Option<String>, Option<String>, String)> {
    let mut statement = db
        .connection()
        .prepare("SELECT before_json, after_json, entity_id FROM audit_log WHERE action = ?1")
        .unwrap();
    statement
        .query_map([action], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn with_no_switches_the_license_decides() {
    let s = setup();
    let loaded = load_entitlements(s.db.connection(), &standard()).unwrap();
    assert_eq!(loaded, standard());
    assert_eq!(loaded.enabled(), VERSION_1_FEATURES);
}

#[test]
fn core_and_platform_features_cannot_be_switched() {
    let mut s = setup();
    for feature in [Feature::CollectionsReceipts, Feature::LocalPasswordSecurity] {
        let error =
            set_feature_enabled(&mut s.db, &s.admin, &standard(), feature, false, Utc::now())
                .unwrap_err();
        assert!(
            matches!(error, StorageError::FeatureNotSwitchable),
            "{error:?}"
        );
    }
    assert!(audit_rows(&s.db, "features.disable").is_empty());
}

#[test]
fn rows_written_outside_the_app_grant_nothing() {
    let s = setup();
    let c = s.db.connection();
    for (key, enabled) in [
        ("collections.receipts", 0),
        ("security.local_password", 0),
        ("unknown.feature", 1),
        ("test.sample_feature", 1),
    ] {
        c.execute(
            "INSERT INTO feature_config (feature_key, enabled, updated_at) VALUES (?1, ?2, 'x')",
            (key, enabled),
        )
        .unwrap();
    }
    // Core and platform features stay on; the test feature (if this build
    // has it) is on only because Standard licenses it.
    let loaded = load_entitlements(c, &standard()).unwrap();
    assert!(loaded.is_enabled(Feature::CollectionsReceipts));
    assert!(loaded.is_enabled(Feature::LocalPasswordSecurity));
    // A license without the test feature: the row cannot turn it on.
    let loaded = load_entitlements(c, &Entitlements::licensed(VERSION_1_FEATURES)).unwrap();
    assert_eq!(loaded.enabled(), VERSION_1_FEATURES);
}

#[cfg(debug_assertions)]
mod test_feature {
    use super::*;

    #[test]
    fn turning_the_test_feature_on_and_off_is_audited() {
        let mut s = setup();
        let feature = Feature::TestSampleFeature;
        set_feature_enabled(&mut s.db, &s.admin, &standard(), feature, true, Utc::now()).unwrap();
        let loaded = load_entitlements(s.db.connection(), &standard()).unwrap();
        assert!(loaded.is_enabled(feature));

        set_feature_enabled(&mut s.db, &s.admin, &standard(), feature, false, Utc::now()).unwrap();
        let loaded = load_entitlements(s.db.connection(), &standard()).unwrap();
        assert!(!loaded.is_enabled(feature));

        let enabled = audit_rows(&s.db, "features.enable");
        assert_eq!(
            enabled,
            [(
                Some(r#"{"enabled":false}"#.to_owned()),
                Some(r#"{"enabled":true}"#.to_owned()),
                "test.sample_feature".to_owned()
            )]
        );
        let disabled = audit_rows(&s.db, "features.disable");
        assert_eq!(disabled.len(), 1);
        assert_eq!(disabled[0].1.as_deref(), Some(r#"{"enabled":false}"#));
        assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
    }

    #[test]
    fn switching_to_the_current_state_writes_nothing() {
        let mut s = setup();
        set_feature_enabled(
            &mut s.db,
            &s.admin,
            &standard(),
            Feature::TestSampleFeature,
            false,
            Utc::now(),
        )
        .unwrap();
        assert!(audit_rows(&s.db, "features.disable").is_empty());
    }

    #[test]
    fn switching_needs_settings_manage() {
        let mut s = setup();
        let error = set_feature_enabled(
            &mut s.db,
            &s.treasurer,
            &standard(),
            Feature::TestSampleFeature,
            true,
            Utc::now(),
        )
        .unwrap_err();
        assert!(matches!(error, StorageError::PermissionDenied), "{error:?}");
        assert!(audit_rows(&s.db, "features.enable").is_empty());
    }

    #[test]
    fn a_switch_cannot_turn_on_what_the_license_lacks() {
        let mut s = setup();
        let error = set_feature_enabled(
            &mut s.db,
            &s.admin,
            &Entitlements::licensed(VERSION_1_FEATURES),
            Feature::TestSampleFeature,
            true,
            Utc::now(),
        )
        .unwrap_err();
        assert!(
            matches!(error, StorageError::FeatureNotLicensed),
            "{error:?}"
        );
    }

    #[test]
    fn with_a_broken_audit_chain_nothing_is_switched() {
        let mut s = setup();
        s.db.connection()
            .execute(
                "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
                [],
            )
            .unwrap();
        assert!(!s.db.verify_audit_chain().unwrap().status().is_intact());
        let error = set_feature_enabled(
            &mut s.db,
            &s.admin,
            &standard(),
            Feature::TestSampleFeature,
            true,
            Utc::now(),
        )
        .unwrap_err();
        assert!(matches!(error, StorageError::AuditChainBroken), "{error:?}");
        let loaded = load_entitlements(s.db.connection(), &standard()).unwrap();
        assert!(!loaded.is_enabled(Feature::TestSampleFeature));
    }
}
