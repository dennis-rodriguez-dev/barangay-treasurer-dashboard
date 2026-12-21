//! The command guard (M1-08): session, then feature, then permission, then
//! the service. These tests call the command functions directly, exactly as
//! the Tauri shell does, so they also show that bypassing the UI changes
//! nothing. Each rule runs twice: with the default entitlements and with
//! every feature on. Time is passed in; nothing sleeps. Synthetic data,
//! temporary folders and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::cell::Cell;
use std::time::Duration;

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::features::VERSION_1_FEATURES;
use treasurer_core::{Edition, Entitlements, Feature, Permission, Role};
use treasurer_storage::commands::{
    self, Access, ChangePasswordRequest, CommandContext, CommandErrorKind, CommandSpec,
    LoginRequest, Secret, SetFeatureEnabledRequest, table,
};
use treasurer_storage::users::{create_first_administrator, create_user, deactivate};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser,
    SAFETY_COPY_FOLDER,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-password";

/// The two configurations CI runs every guard rule with.
fn configurations() -> [(&'static str, Entitlements); 2] {
    let default = Entitlements::for_edition(Edition::Standard);
    let all_on = default.clone().with_all_switched_on();
    [
        ("default entitlements", default),
        ("all features on", all_on),
    ]
}

struct Setup {
    _dir: TempDir,
    context: CommandContext,
    admin: Actor,
    ids: [(Role, i64); 4],
}

/// A database with one active user per role, none of whom must change the
/// password, and a context holding it with `licensed`.
fn setup(licensed: Entitlements) -> Setup {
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
    let mut ids = [(Role::Administrator, admin.user_id); 4];
    for (slot, (role, name)) in ids.iter_mut().skip(1).zip([
        (Role::Treasurer, "treasurer"),
        (Role::Encoder, "encoder"),
        (Role::Viewer, "viewer"),
    ]) {
        let id = create_user(
            &mut db,
            &HASHER,
            &admin,
            &NewUser {
                username: name,
                full_name: "Synthetic Person",
                role: Role::Treasurer,
                password: PASSWORD,
            },
        )
        .unwrap()
        .user
        .id;
        give_legacy_role(&db, id, role);
        clear_change_flag(&db, id);
        *slot = (role, id);
    }
    Setup {
        _dir: dir,
        context: CommandContext::new(Some(db), Authenticator::new(HASHER), licensed),
        admin,
        ids,
    }
}

/// Test data set-up only: the change-at-first-login flag is tested on its
/// own below.
fn clear_change_flag(db: &Database, user_id: i64) {
    db.connection()
        .execute(
            "UPDATE users SET must_change_password = 0 WHERE id = ?1",
            [user_id],
        )
        .unwrap();
}

/// Test data set-up only: an Encoder or Viewer account can no longer be
/// created (decision 0011), so one is made as a Treasurer and given the old
/// role directly, like an account made before that decision.
fn give_legacy_role(db: &Database, user_id: i64, role: Role) {
    db.connection()
        .execute(
            "UPDATE users SET role_id = (SELECT id FROM roles WHERE key = ?1) WHERE id = ?2",
            (role.key(), user_id),
        )
        .unwrap();
}

fn db(s: &mut Setup) -> &mut Database {
    s.context.database_mut().unwrap()
}

fn login(s: &mut Setup, username: &str, now: Moment) {
    commands::login(
        &mut s.context,
        LoginRequest {
            username: username.to_owned(),
            password: Secret::new(PASSWORD),
        },
        now,
    )
    .unwrap();
}

fn username(role: Role) -> &'static str {
    match role {
        Role::Administrator => "admin",
        Role::Treasurer => "treasurer",
        Role::Encoder => "encoder",
        Role::Viewer => "viewer",
    }
}

fn later(start: Moment, minutes: u64) -> Moment {
    start.later(Duration::from_secs(minutes * 60))
}

fn count(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn spec(access: Access) -> CommandSpec {
    CommandSpec {
        name: "test_command",
        access,
        counts_as_activity: true,
        allowed_before_password_change: false,
    }
}

/// Runs `spec` with a service that counts its calls. Returns the error kind,
/// or `None` if the service ran, and asserts the service ran only then.
fn try_run(s: &mut Setup, spec: &CommandSpec, now: Moment) -> Option<CommandErrorKind> {
    let calls = Cell::new(0);
    let result = s.context.run(spec, now, |_| {
        calls.set(calls.get() + 1);
        Ok(())
    });
    match result {
        Ok(()) => {
            assert_eq!(calls.get(), 1);
            None
        }
        Err(error) => {
            assert_eq!(calls.get(), 0, "the service ran although refused");
            Some(error.kind)
        }
    }
}

fn kind<T: std::fmt::Debug>(result: Result<T, commands::CommandError>) -> CommandErrorKind {
    result.unwrap_err().kind
}

// ----- Session ---------------------------------------------------------------

#[test]
fn without_a_session_every_guarded_command_is_refused() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        let not_signed_in = CommandErrorKind::NotSignedIn;
        assert_eq!(
            kind(commands::get_session(&mut s.context, now)),
            not_signed_in,
            "{name}"
        );
        assert_eq!(
            kind(commands::logout(&mut s.context, now)),
            not_signed_in,
            "{name}"
        );
        assert_eq!(
            kind(commands::lock(&mut s.context, now)),
            not_signed_in,
            "{name}"
        );
        let change = ChangePasswordRequest {
            current_password: Secret::new(PASSWORD),
            new_password: Secret::new("another-synthetic-password"),
        };
        assert_eq!(
            kind(commands::change_password(&mut s.context, change, now)),
            not_signed_in,
            "{name}"
        );
        let switch = SetFeatureEnabledRequest {
            feature_key: "dashboard.overview".into(),
            enabled: false,
        };
        assert_eq!(
            kind(commands::set_feature_enabled(&mut s.context, switch, now)),
            not_signed_in,
            "{name}"
        );
        let any = spec(Access::Permitted {
            feature: Feature::DashboardOverview,
            permission: Permission::DashboardView,
        });
        assert_eq!(try_run(&mut s, &any, now), Some(not_signed_in), "{name}");
    }
}

#[test]
fn an_idle_session_is_ended_as_timeout_and_audited() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let start = Moment::now();
        login(&mut s, "treasurer", start);
        let any = spec(Access::SignedIn {
            feature: Feature::DashboardOverview,
        });
        assert_eq!(try_run(&mut s, &any, later(start, 9)), None, "{name}");
        // Activity at 9 minutes postpones the auto-lock to 19.
        assert_eq!(try_run(&mut s, &any, later(start, 18)), None, "{name}");
        assert_eq!(
            try_run(&mut s, &any, later(start, 29)),
            Some(CommandErrorKind::SessionEnded),
            "{name}"
        );
        let timeouts = count(
            db(&mut s),
            "SELECT count(*) FROM audit_log WHERE action = 'auth.timeout'",
        );
        assert_eq!(timeouts, 1, "{name}");
        let reason: String = db(&mut s)
            .connection()
            .query_row("SELECT end_reason FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(reason, "timeout", "{name}");
        assert_eq!(
            try_run(&mut s, &any, later(start, 30)),
            Some(CommandErrorKind::NotSignedIn),
            "{name}"
        );
    }
}

#[test]
fn reading_the_session_does_not_postpone_the_auto_lock() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let start = Moment::now();
        login(&mut s, "treasurer", start);
        for minute in [3, 6, 9] {
            assert!(
                commands::get_session(&mut s.context, later(start, minute)).is_ok(),
                "{name}"
            );
        }
        assert_eq!(
            kind(commands::get_session(&mut s.context, later(start, 11))),
            CommandErrorKind::SessionEnded,
            "{name}"
        );
    }
}

#[test]
fn a_deactivated_user_is_refused_at_the_next_command() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        login(&mut s, "treasurer", now);
        assert!(commands::get_session(&mut s.context, now).is_ok(), "{name}");
        let treasurer = s.ids[1].1;
        let admin = s.admin;
        deactivate(db(&mut s), &admin, treasurer).unwrap();
        assert_eq!(
            kind(commands::get_session(&mut s.context, now)),
            CommandErrorKind::SessionEnded,
            "{name}"
        );
        assert_eq!(
            kind(commands::get_session(&mut s.context, now)),
            CommandErrorKind::NotSignedIn,
            "{name}"
        );
    }
}

#[test]
fn a_session_ended_in_the_database_is_refused() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        login(&mut s, "encoder", now);
        db(&mut s)
            .connection()
            .execute(
                "UPDATE sessions SET ended_at = '2026-12-18T00:00:00Z', end_reason = 'replaced'",
                [],
            )
            .unwrap();
        assert_eq!(
            kind(commands::get_session(&mut s.context, now)),
            CommandErrorKind::SessionEnded,
            "{name}"
        );
    }
}

#[test]
fn a_role_change_applies_at_the_next_command() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        login(&mut s, "treasurer", now);
        let post = spec(Access::Permitted {
            feature: Feature::CollectionsReceipts,
            permission: Permission::CollectionsPost,
        });
        assert_eq!(try_run(&mut s, &post, now), None, "{name}");
        let (admin, treasurer) = (s.admin, s.ids[1].1);
        treasurer_storage::users::change_role(
            db(&mut s),
            &HASHER,
            &admin,
            treasurer,
            Role::Administrator,
        )
        .unwrap();
        // The guard re-reads the user, so the new role applies at once.
        assert_eq!(
            try_run(&mut s, &post, now),
            Some(CommandErrorKind::PermissionDenied),
            "{name}"
        );
    }
}

#[test]
fn a_user_who_must_change_the_password_can_only_change_it() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        let admin = s.admin;
        create_user(
            db(&mut s),
            &HASHER,
            &admin,
            &NewUser {
                username: "admin2",
                full_name: "Second Admin",
                role: Role::Administrator,
                password: PASSWORD,
            },
        )
        .unwrap();
        login(&mut s, "admin2", now);
        let info = commands::get_session(&mut s.context, now).unwrap();
        assert!(info.must_change_password, "{name}");
        let switch = || SetFeatureEnabledRequest {
            feature_key: "dashboard.overview".into(),
            enabled: false,
        };
        assert_eq!(
            kind(commands::set_feature_enabled(&mut s.context, switch(), now)),
            CommandErrorKind::PasswordChangeRequired,
            "{name}"
        );
        let view = spec(Access::Permitted {
            feature: Feature::DashboardOverview,
            permission: Permission::DashboardView,
        });
        assert_eq!(
            try_run(&mut s, &view, now),
            Some(CommandErrorKind::PasswordChangeRequired),
            "{name}"
        );
        commands::change_password(
            &mut s.context,
            ChangePasswordRequest {
                current_password: Secret::new(PASSWORD),
                new_password: Secret::new("a-new-synthetic-password"),
            },
            now,
        )
        .unwrap();
        assert_eq!(try_run(&mut s, &view, now), None, "{name}");
        // The guard passed; the service refuses a core feature.
        let error = commands::set_feature_enabled(&mut s.context, switch(), now).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Failed, "{name}");
        assert!(
            error.message.contains("cannot be turned on or off"),
            "{name}"
        );
    }
}

#[test]
fn logout_and_lock_end_the_session_with_their_reason() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        login(&mut s, "viewer", now);
        commands::logout(&mut s.context, now).unwrap();
        assert!(!s.context.has_session(), "{name}");
        login(&mut s, "viewer", now);
        commands::lock(&mut s.context, now).unwrap();
        assert_eq!(
            kind(commands::get_session(&mut s.context, now)),
            CommandErrorKind::NotSignedIn,
            "{name}"
        );
        let actions = |db: &Database, action: &str| {
            db.connection()
                .query_row(
                    "SELECT count(*) FROM audit_log WHERE action = ?1",
                    [action],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap()
        };
        assert_eq!(actions(db(&mut s), "auth.logout"), 1, "{name}");
        assert_eq!(actions(db(&mut s), "auth.lock"), 1, "{name}");
    }
}

// ----- Feature ---------------------------------------------------------------

#[test]
fn a_feature_the_license_lacks_blocks_its_commands() {
    for (name, entitlements) in [
        (
            "license without collections",
            Entitlements::licensed([Feature::DashboardOverview]),
        ),
        (
            "license without collections, all on",
            Entitlements::licensed([Feature::DashboardOverview]).with_all_switched_on(),
        ),
    ] {
        let mut s = setup(entitlements);
        let now = Moment::now();
        login(&mut s, "treasurer", now);
        let post = spec(Access::Permitted {
            feature: Feature::CollectionsReceipts,
            permission: Permission::CollectionsPost,
        });
        assert_eq!(
            try_run(&mut s, &post, now),
            Some(CommandErrorKind::FeatureUnavailable),
            "{name}"
        );
        // Platform features stay on, so the user can still see the session
        // and log out.
        let info = commands::get_session(&mut s.context, now).unwrap();
        let keys: Vec<&str> = info.features.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "dashboard.overview",
                "offline.support",
                "license.activation",
                "security.local_password"
            ],
            "{name}"
        );
        commands::logout(&mut s.context, now).unwrap();
    }
}

#[test]
fn the_feature_is_checked_before_the_permission() {
    for (name, entitlements) in configurations() {
        let mut s = setup(Entitlements::licensed(
            entitlements
                .enabled()
                .into_iter()
                .filter(|f| *f != Feature::BudgetMonitoring),
        ));
        let now = Moment::now();
        // The Viewer lacks budget.manage, and the feature is off: the
        // feature is reported, because it is checked first.
        login(&mut s, "viewer", now);
        let budget = spec(Access::Permitted {
            feature: Feature::BudgetMonitoring,
            permission: Permission::BudgetManage,
        });
        assert_eq!(
            try_run(&mut s, &budget, now),
            Some(CommandErrorKind::FeatureUnavailable),
            "{name}"
        );
        // Without a session, the session is reported first.
        commands::logout(&mut s.context, now).unwrap();
        assert_eq!(
            try_run(&mut s, &budget, now),
            Some(CommandErrorKind::NotSignedIn),
            "{name}"
        );
    }
}

#[cfg(debug_assertions)]
mod test_feature {
    use super::*;

    fn sample_command() -> CommandSpec {
        spec(Access::Permitted {
            feature: Feature::TestSampleFeature,
            permission: Permission::DashboardView,
        })
    }

    fn switch(s: &mut Setup, enabled: bool, now: Moment) {
        commands::set_feature_enabled(
            &mut s.context,
            SetFeatureEnabledRequest {
                feature_key: Feature::TestSampleFeature.key().into(),
                enabled,
            },
            now,
        )
        .unwrap();
    }

    /// The M1-07 "Done when": turning off a test feature blocks its
    /// commands.
    #[test]
    fn turning_off_the_test_feature_blocks_its_commands() {
        let mut s = setup(Entitlements::for_edition(Edition::Standard));
        let now = Moment::now();
        login(&mut s, "admin", now);
        // Off by default.
        assert_eq!(
            try_run(&mut s, &sample_command(), now),
            Some(CommandErrorKind::FeatureUnavailable)
        );
        switch(&mut s, true, now);
        assert_eq!(try_run(&mut s, &sample_command(), now), None);
        switch(&mut s, false, now);
        assert_eq!(
            try_run(&mut s, &sample_command(), now),
            Some(CommandErrorKind::FeatureUnavailable)
        );
        // It is gone from the session's feature list too.
        let info = commands::get_session(&mut s.context, now).unwrap();
        assert!(info.features.iter().all(|f| f.key != "test.sample_feature"));
    }

    #[test]
    fn with_all_features_on_the_test_feature_runs_until_switched_off() {
        let all_on = Entitlements::for_edition(Edition::Standard).with_all_switched_on();
        let mut s = setup(all_on);
        let now = Moment::now();
        login(&mut s, "admin", now);
        assert_eq!(try_run(&mut s, &sample_command(), now), None);
        let info = commands::get_session(&mut s.context, now).unwrap();
        assert!(
            info.features
                .iter()
                .any(|f| f.key == "test.sample_feature" && f.switchable)
        );
        switch(&mut s, false, now);
        assert_eq!(
            try_run(&mut s, &sample_command(), now),
            Some(CommandErrorKind::FeatureUnavailable)
        );
    }

    #[test]
    fn a_read_only_session_cannot_switch_a_feature() {
        let mut s = setup(Entitlements::for_edition(Edition::Standard));
        db(&mut s)
            .connection()
            .execute(
                "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
                [],
            )
            .unwrap();
        assert!(
            !db(&mut s)
                .verify_audit_chain()
                .unwrap()
                .status()
                .is_intact()
        );
        let now = Moment::now();
        login(&mut s, "admin", now);
        let info = commands::get_session(&mut s.context, now).unwrap();
        assert!(info.read_only);
        let error = commands::set_feature_enabled(
            &mut s.context,
            SetFeatureEnabledRequest {
                feature_key: Feature::TestSampleFeature.key().into(),
                enabled: true,
            },
            now,
        )
        .unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::ReadOnly);
        assert_eq!(
            try_run(&mut s, &sample_command(), now),
            Some(CommandErrorKind::FeatureUnavailable)
        );
    }
}

// ----- Permission ------------------------------------------------------------

#[test]
fn every_permission_as_every_role_through_the_guard_matches_the_matrix() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        for (role, _) in s.ids {
            login(&mut s, username(role), now);
            for permission in Permission::ALL {
                let command = spec(Access::Permitted {
                    feature: Feature::DashboardOverview,
                    permission,
                });
                let expected =
                    (!role.allows(permission)).then_some(CommandErrorKind::PermissionDenied);
                assert_eq!(
                    try_run(&mut s, &command, now),
                    expected,
                    "{name}: {role} {permission}"
                );
            }
            let info = commands::get_session(&mut s.context, now).unwrap();
            let held: Vec<String> = role
                .permissions()
                .iter()
                .map(|p| p.key().to_owned())
                .collect();
            assert_eq!(info.permissions, held, "{name}: {role}");
            assert_eq!(info.user.role, role.key(), "{name}");
            commands::logout(&mut s.context, now).unwrap();
        }
    }
}

/// The M1-08 "Done when": a command called without permission is refused
/// even if the UI is bypassed. The command function is called directly,
/// with a well-formed request, by a signed-in Treasurer.
#[test]
fn a_command_without_permission_is_refused_even_if_the_ui_is_bypassed() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        for role in [Role::Treasurer, Role::Encoder, Role::Viewer] {
            login(&mut s, username(role), now);
            let audit_before = count(db(&mut s), "SELECT count(*) FROM audit_log");
            for key in Feature::ALL.iter().map(|f| f.key()) {
                for enabled in [true, false] {
                    let error = commands::set_feature_enabled(
                        &mut s.context,
                        SetFeatureEnabledRequest {
                            feature_key: key.into(),
                            enabled,
                        },
                        now,
                    )
                    .unwrap_err();
                    assert_eq!(
                        error.kind,
                        CommandErrorKind::PermissionDenied,
                        "{name}: {role}"
                    );
                }
            }
            assert_eq!(
                count(db(&mut s), "SELECT count(*) FROM feature_config"),
                0,
                "{name}"
            );
            assert_eq!(
                count(db(&mut s), "SELECT count(*) FROM audit_log"),
                audit_before,
                "{name}: a refused command wrote something"
            );
            commands::logout(&mut s.context, now).unwrap();
        }
    }
}

// ----- Public commands and wiring ----------------------------------------------

#[test]
fn public_and_guarded_entry_points_cannot_be_swapped() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);
    assert_eq!(
        try_run(&mut s, &table::LOGIN, now),
        Some(CommandErrorKind::Failed)
    );
    let public = s
        .context
        .run_public(&table::SET_FEATURE_ENABLED, |_| Ok(()))
        .unwrap_err();
    assert_eq!(public.kind, CommandErrorKind::Failed);
    let public = s
        .context
        .run_public(&table::GET_SESSION, |_| Ok(()))
        .unwrap_err();
    assert_eq!(public.kind, CommandErrorKind::Failed);
}

#[test]
fn without_a_database_commands_say_so() {
    let mut context = CommandContext::new(
        None,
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
    );
    assert_eq!(kind(login), CommandErrorKind::DatabaseUnavailable);
    assert_eq!(
        kind(commands::get_session(&mut context, now)),
        CommandErrorKind::DatabaseUnavailable
    );
}

#[test]
fn a_failed_login_gives_the_same_message_and_no_session() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    let error = commands::login(
        &mut s.context,
        LoginRequest {
            username: "treasurer".into(),
            password: Secret::new("not-the-password"),
        },
        now,
    )
    .unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    assert_eq!(error.message, "The username or password is incorrect.");
    assert!(!s.context.has_session());
}

#[test]
fn the_standard_license_shows_every_requirement_in_the_session() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "viewer", now);
    let info = commands::get_session(&mut s.context, now).unwrap();
    let keys: Vec<&str> = info.features.iter().map(|f| f.key.as_str()).collect();
    let expected: Vec<&str> = VERSION_1_FEATURES.iter().map(|f| f.key()).collect();
    assert_eq!(keys, expected);
    assert!(info.features.iter().all(|f| !f.switchable));
    assert_eq!(info.auto_lock_minutes, 10);
    assert!(!info.read_only);
}

// ----- Session info for the app shell (M1-09) --------------------------------

#[test]
fn the_session_carries_the_barangay_name_once_the_profile_exists() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        login(&mut s, "viewer", now);
        let info = commands::get_session(&mut s.context, now).unwrap();
        assert_eq!(info.barangay_name, None, "{name}");
        // Test data set-up only: the profile screen comes in M1-10.
        db(&mut s)
            .connection()
            .execute(
                "INSERT INTO barangay_profile \
                 (id, barangay_name, municipality, province, region, created_at, updated_at) \
                 VALUES (1, 'Barangay Synthetic', 'Sample Town', 'Sample Province', \
                 'Region X', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                [],
            )
            .unwrap();
        let info = commands::get_session(&mut s.context, now).unwrap();
        assert_eq!(
            info.barangay_name.as_deref(),
            Some("Barangay Synthetic"),
            "{name}"
        );
    }
}

#[test]
fn the_session_menu_is_the_rust_menu_for_the_current_role() {
    for (name, entitlements) in configurations() {
        for role in Role::ALL {
            let mut s = setup(entitlements.clone());
            let now = Moment::now();
            login(&mut s, username(role), now);
            let info = commands::get_session(&mut s.context, now).unwrap();
            let keys: Vec<&str> = info.menu.iter().map(|entry| entry.key.as_str()).collect();
            let expected: Vec<&str> = treasurer_core::menu_for(role, &entitlements)
                .into_iter()
                .map(|page| page.key())
                .collect();
            assert_eq!(keys, expected, "{name} {role:?}");
            assert_eq!(keys.first(), Some(&"dashboard"), "{name} {role:?}");
            // The development gallery follows the test feature's switch.
            let gallery = keys.contains(&"component-gallery");
            assert_eq!(
                gallery,
                cfg!(debug_assertions) && name == "all features on",
                "{name} {role:?}"
            );
        }
    }
}

#[test]
fn turning_off_the_test_feature_removes_its_page_from_the_menu() {
    let all_on = Entitlements::for_edition(Edition::Standard).with_all_switched_on();
    let mut s = setup(all_on);
    let now = Moment::now();
    login(&mut s, "admin", now);
    let has_gallery = |s: &mut Setup| {
        commands::get_session(&mut s.context, now)
            .unwrap()
            .menu
            .iter()
            .any(|entry| entry.key == "component-gallery")
    };
    // Debug builds only have the test feature (decision 0007, rule 3).
    if !cfg!(debug_assertions) {
        assert!(!has_gallery(&mut s));
        return;
    }
    let switch = |enabled| SetFeatureEnabledRequest {
        feature_key: "test.sample_feature".into(),
        enabled,
    };
    commands::set_feature_enabled(&mut s.context, switch(true), now).unwrap();
    assert!(has_gallery(&mut s));
    commands::set_feature_enabled(&mut s.context, switch(false), now).unwrap();
    assert!(!has_gallery(&mut s));
}

// ----- record_activity (M1-09, decision 0008) --------------------------------

#[test]
fn record_activity_is_refused_without_a_session() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        assert_eq!(
            kind(commands::record_activity(&mut s.context, now)),
            CommandErrorKind::NotSignedIn,
            "{name}"
        );
        login(&mut s, "encoder", now);
        commands::lock(&mut s.context, now).unwrap();
        assert_eq!(
            kind(commands::record_activity(&mut s.context, now)),
            CommandErrorKind::NotSignedIn,
            "{name}"
        );
    }
}

#[test]
fn record_activity_postpones_the_auto_lock() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let start = Moment::now();
        login(&mut s, "encoder", start);
        for minute in [8, 16, 24] {
            commands::record_activity(&mut s.context, later(start, minute)).unwrap();
        }
        // Last activity at 24 minutes: still open at 33, ended at 35.
        assert!(
            commands::get_session(&mut s.context, later(start, 33)).is_ok(),
            "{name}"
        );
        assert_eq!(
            kind(commands::get_session(&mut s.context, later(start, 35))),
            CommandErrorKind::SessionEnded,
            "{name}"
        );
    }
}

#[test]
fn record_activity_cannot_revive_an_idle_session() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let start = Moment::now();
        login(&mut s, "encoder", start);
        assert_eq!(
            kind(commands::record_activity(&mut s.context, later(start, 11))),
            CommandErrorKind::SessionEnded,
            "{name}"
        );
        assert_eq!(
            kind(commands::get_session(&mut s.context, later(start, 11))),
            CommandErrorKind::NotSignedIn,
            "{name}"
        );
    }
}

#[test]
fn record_activity_is_allowed_before_a_password_change_and_changes_nothing() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        let admin = s.admin;
        create_user(
            db(&mut s),
            &HASHER,
            &admin,
            &NewUser {
                username: "newcomer",
                full_name: "New Synthetic Person",
                role: Role::Treasurer,
                password: PASSWORD,
            },
        )
        .unwrap();
        login(&mut s, "newcomer", now);
        let audit_before = count(db(&mut s), "SELECT count(*) FROM audit_log");
        commands::record_activity(&mut s.context, now).unwrap();
        let audit_after = count(db(&mut s), "SELECT count(*) FROM audit_log");
        assert_eq!(audit_before, audit_after, "{name}");
    }
}

#[test]
fn record_activity_is_refused_when_the_user_is_deactivated() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        login(&mut s, "encoder", now);
        let admin = s.admin;
        let encoder = s.ids[2].1;
        deactivate(db(&mut s), &admin, encoder).unwrap();
        assert_eq!(
            kind(commands::record_activity(&mut s.context, now)),
            CommandErrorKind::SessionEnded,
            "{name}"
        );
    }
}

// ----- get_dashboard (M1-15, decision 0009) ----------------------------------

#[test]
fn get_dashboard_is_refused_without_a_session() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        assert_eq!(
            kind(commands::get_dashboard(&mut s.context, now)),
            CommandErrorKind::NotSignedIn,
            "{name}"
        );
        login(&mut s, "viewer", now);
        commands::lock(&mut s.context, now).unwrap();
        assert_eq!(
            kind(commands::get_dashboard(&mut s.context, now)),
            CommandErrorKind::NotSignedIn,
            "{name}"
        );
    }
}

#[test]
fn get_dashboard_does_not_postpone_the_auto_lock() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let start = Moment::now();
        login(&mut s, "treasurer", start);
        for minute in [3, 6, 9] {
            assert!(
                commands::get_dashboard(&mut s.context, later(start, minute)).is_ok(),
                "{name}"
            );
        }
        assert_eq!(
            kind(commands::get_dashboard(&mut s.context, later(start, 11))),
            CommandErrorKind::SessionEnded,
            "{name}"
        );
    }
}

#[test]
fn get_dashboard_is_refused_when_the_dashboard_feature_is_off() {
    let mut s = setup(Entitlements::platform_only());
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    assert_eq!(
        kind(commands::get_dashboard(&mut s.context, now)),
        CommandErrorKind::FeatureUnavailable
    );
}

#[test]
fn get_dashboard_is_refused_before_a_password_change() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        let admin = s.admin;
        create_user(
            db(&mut s),
            &HASHER,
            &admin,
            &NewUser {
                username: "newcomer",
                full_name: "New Synthetic Person",
                role: Role::Treasurer,
                password: PASSWORD,
            },
        )
        .unwrap();
        login(&mut s, "newcomer", now);
        assert_eq!(
            kind(commands::get_dashboard(&mut s.context, now)),
            CommandErrorKind::PasswordChangeRequired,
            "{name}"
        );
    }
}

#[test]
fn every_role_gets_the_dashboard_with_the_rust_widget_list_and_no_audit_entry() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements.clone());
        for role in Role::ALL {
            let now = Moment::now();
            login(&mut s, username(role), now);
            let audit_before = count(db(&mut s), "SELECT count(*) FROM audit_log");
            let dashboard = commands::get_dashboard(&mut s.context, now).unwrap();
            let audit_after = count(db(&mut s), "SELECT count(*) FROM audit_log");
            assert_eq!(audit_before, audit_after, "{name} {role:?}");
            let keys: Vec<&str> = dashboard.widgets.iter().map(|w| w.key.as_str()).collect();
            let expected: Vec<&str> = treasurer_core::widgets_for(role, &entitlements)
                .into_iter()
                .map(|widget| widget.key())
                .collect();
            assert_eq!(keys, expected, "{name} {role:?}");
            let sample = keys.contains(&"development-sample");
            assert_eq!(
                sample,
                cfg!(debug_assertions) && name == "all features on",
                "{name} {role:?}"
            );
            commands::logout(&mut s.context, now).unwrap();
        }
        db(&mut s).verify_audit_chain().unwrap();
    }
}

#[test]
fn get_dashboard_gives_the_date_in_philippine_time() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment {
        utc: chrono::DateTime::parse_from_rfc3339("2026-12-18T17:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc),
        instant: std::time::Instant::now(),
    };
    login(&mut s, "viewer", now);
    let dashboard = commands::get_dashboard(&mut s.context, now).unwrap();
    assert_eq!(dashboard.today, "2026-12-19");
    assert_eq!(dashboard.today_label, "Saturday, 19 December 2026");
}

#[test]
fn get_dashboard_works_in_a_read_only_session() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    db(&mut s)
        .connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(
        !db(&mut s)
            .verify_audit_chain()
            .unwrap()
            .status()
            .is_intact()
    );
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    assert!(
        commands::get_session(&mut s.context, now)
            .unwrap()
            .read_only
    );
    assert!(commands::get_dashboard(&mut s.context, now).is_ok());
}
