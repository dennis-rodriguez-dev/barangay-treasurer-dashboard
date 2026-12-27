//! The command table and what crosses to the UI (M1-08). Synthetic data,
//! temporary folders and an in-memory key.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{Edition, Entitlements};
use treasurer_storage::commands::{
    self, Access, CommandContext, LoginRequest, RecoveryResetRequest, Secret, table,
};
use treasurer_storage::users::create_first_administrator;
use treasurer_storage::{
    Authenticator, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, SAFETY_COPY_FOLDER,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-admin-password";

/// The command names registered in the Tauri shell's `generate_handler!`.
fn registered_in_the_shell() -> BTreeSet<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/src/lib.rs");
    let source = std::fs::read_to_string(path).unwrap();
    let start = source.find("generate_handler![").unwrap() + "generate_handler![".len();
    let end = start + source[start..].find(']').unwrap();
    source[start..end]
        .split(',')
        .filter_map(|entry| {
            let code = entry
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<String>();
            let name = code.trim().rsplit("::").next()?.trim().to_owned();
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

#[test]
fn the_shell_registers_exactly_the_commands_in_the_table() {
    let table: BTreeSet<String> = table::COMMANDS
        .iter()
        .map(|spec| spec.name.to_owned())
        .collect();
    assert_eq!(
        table.len(),
        table::COMMANDS.len(),
        "duplicate command names"
    );
    assert_eq!(registered_in_the_shell(), table);
}

#[test]
/// Decision 0007 listed three; decision 0014 adds first-run setup, and
/// decision 0019 (rule 18) the three that restore when nobody can log in.
fn only_these_seven_commands_are_public() {
    let public: Vec<&str> = table::COMMANDS
        .iter()
        .filter(|spec| spec.access == Access::Public)
        .map(|spec| spec.name)
        .collect();
    assert_eq!(
        public,
        [
            "get_database_status",
            "login",
            "reset_password_with_recovery_code",
            "complete_first_run_setup",
            "choose_recovery_file",
            "check_recovery_file",
            "restore_recovery_file"
        ]
    );
}

#[test]
fn only_session_commands_are_allowed_before_a_password_change() {
    for spec in table::COMMANDS {
        if spec.allowed_before_password_change && spec.access != Access::Public {
            assert!(
                matches!(
                    spec.name,
                    "get_session" | "logout" | "lock" | "change_password" | "record_activity"
                ),
                "{}",
                spec.name
            );
        }
    }
}

#[test]
fn passwords_are_redacted_and_unknown_fields_refused() {
    let request: LoginRequest =
        serde_json::from_str(r#"{"username":"admin","password":"synthetic-typed-secret"}"#)
            .unwrap();
    assert_eq!(request.password.expose(), "synthetic-typed-secret");
    assert!(!format!("{request:?}").contains("synthetic-typed-secret"));
    let extra = r#"{"username":"admin","password":"x","role":"administrator"}"#;
    assert!(serde_json::from_str::<LoginRequest>(extra).is_err());
}

#[test]
fn no_response_holds_a_password_hash_or_session_token() {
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
        create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", PASSWORD).unwrap();
    let code = admin.recovery_code.unwrap();
    let mut context = CommandContext::new(
        Some(db),
        Authenticator::new(HASHER),
        Entitlements::for_edition(Edition::Standard),
    );
    let now = Moment::now();
    let login = commands::login(
        &mut context,
        LoginRequest {
            username: "admin".into(),
            password: Secret::new(PASSWORD),
        },
        now,
    )
    .unwrap();
    let session = commands::get_session(&mut context, now).unwrap();
    let dashboard = commands::get_dashboard(&mut context, now).unwrap();
    let settings = commands::get_settings(&mut context, now).unwrap();
    let security = commands::get_security_settings(&mut context, now).unwrap();
    let (session_id, password_hash, code_hash): (String, String, String) = context
        .database_mut()
        .unwrap()
        .connection()
        .query_row(
            "SELECT sessions.id, users.password_hash, users.recovery_code_hash \
             FROM sessions JOIN users ON users.id = sessions.user_id",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    for json in [
        serde_json::to_string(&login).unwrap(),
        serde_json::to_string(&session).unwrap(),
        serde_json::to_string(&dashboard).unwrap(),
        serde_json::to_string(&settings).unwrap(),
        serde_json::to_string(&security).unwrap(),
    ] {
        for secret in [
            PASSWORD,
            session_id.as_str(),
            password_hash.as_str(),
            code_hash.as_str(),
        ] {
            assert!(!json.contains(secret), "{json}");
        }
        assert!(!json.contains("argon2"), "{json}");
    }

    // The recovery reset returns only the new code to print, and its Debug
    // form hides it.
    commands::logout(&mut context, now).unwrap();
    let reset = commands::reset_password_with_recovery_code(
        &mut context,
        RecoveryResetRequest {
            username: "admin".into(),
            recovery_code: Secret::new(code.as_str()),
            new_password: Secret::new("another-synthetic-password"),
        },
        now,
    )
    .unwrap();
    assert_eq!(reset.new_recovery_code.len(), 23);
    assert!(!format!("{reset:?}").contains(&reset.new_recovery_code));
    let json = serde_json::to_string(&reset).unwrap();
    assert!(!json.contains("another-synthetic-password"));
    assert!(!json.contains("argon2"));
}

#[test]
fn get_dashboard_is_a_guarded_read_that_is_not_activity() {
    assert_eq!(
        table::GET_DASHBOARD,
        commands::CommandSpec {
            name: "get_dashboard",
            access: Access::Permitted {
                feature: treasurer_core::Feature::DashboardOverview,
                permission: treasurer_core::Permission::DashboardView,
            },
            counts_as_activity: false,
            allowed_before_password_change: false,
        }
    );
}

#[test]
fn the_settings_and_fiscal_year_commands_have_the_approved_guards() {
    use treasurer_core::{Feature, Permission};
    let expected = [
        (table::GET_SETTINGS, Feature::OfflineSupport, false),
        (table::SAVE_BARANGAY_PROFILE, Feature::OfflineSupport, true),
        (table::SAVE_SIGNATORIES, Feature::OfflineSupport, true),
        (table::SAVE_NUMBERING, Feature::OfflineSupport, true),
        (table::SAVE_DISPLAY, Feature::OfflineSupport, true),
        (
            table::GET_SECURITY_SETTINGS,
            Feature::LocalPasswordSecurity,
            false,
        ),
        (
            table::SAVE_SECURITY_SETTINGS,
            Feature::LocalPasswordSecurity,
            true,
        ),
    ];
    for (spec, feature, activity) in expected {
        assert_eq!(
            spec.access,
            Access::Permitted {
                feature,
                permission: Permission::SettingsManage,
            },
            "{}",
            spec.name
        );
        assert_eq!(spec.counts_as_activity, activity, "{}", spec.name);
        assert!(!spec.allowed_before_password_change, "{}", spec.name);
    }
    for (spec, activity) in [
        (table::LIST_FISCAL_YEARS, false),
        (table::CREATE_FISCAL_YEAR, true),
    ] {
        assert_eq!(
            spec.access,
            Access::Permitted {
                feature: Feature::FundsMonitoring,
                permission: Permission::FiscalYearsManage,
            },
            "{}",
            spec.name
        );
        assert_eq!(spec.counts_as_activity, activity, "{}", spec.name);
        assert!(!spec.allowed_before_password_change, "{}", spec.name);
    }
}

#[test]
fn restoring_over_records_needs_the_administrator_permission() {
    use treasurer_core::{Feature, Permission};
    for spec in [
        table::CHOOSE_RESTORE_FILE,
        table::CHECK_RESTORE_FILE,
        table::RESTORE_BACKUP,
    ] {
        assert_eq!(
            spec.access,
            Access::Permitted {
                feature: Feature::BackupRestore,
                permission: Permission::BackupRestore,
            },
            "{}",
            spec.name
        );
        assert!(!spec.allowed_before_password_change, "{}", spec.name);
    }
}
