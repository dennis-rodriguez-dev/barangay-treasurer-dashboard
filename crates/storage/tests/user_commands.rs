//! The Users, Audit log and About commands (M1-13, decision 0011) through
//! the command guard, exactly as the Tauri shell calls them: session, then
//! feature, then permission, then the service. Synthetic data, temporary
//! folders and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use rusqlite::types::ValueRef;
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{Edition, Entitlements, Role};
use treasurer_storage::commands::{
    self, ChangeUserRoleRequest, CommandError, CommandErrorKind, CreateFiscalYearRequest,
    CreateUserRequest, ListAuditLogRequest, LoginRequest, Secret, UserIdRequest,
};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, Authenticator, CommandContext, DATABASE_FILE_NAME, Database, MemoryKeyProvider,
    Migrator, NewUser, SAFETY_COPY_FOLDER,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-password";

fn configurations() -> [(&'static str, Entitlements); 3] {
    let default = Entitlements::for_edition(Edition::Standard);
    let all_on = default.clone().with_all_switched_on();
    [
        ("no license", Entitlements::platform_only()),
        ("default entitlements", default),
        ("all features on", all_on),
    ]
}

struct Setup {
    _dir: TempDir,
    context: CommandContext,
}

/// One active user per role, none of whom must change the password. The
/// Encoder and Viewer stand for accounts made before decision 0011.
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
    for (role, name) in [
        (Role::Treasurer, "treasurer"),
        (Role::Encoder, "encoder"),
        (Role::Viewer, "viewer"),
    ] {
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
    }
    // Test set-up only: the change-at-first-login rule has its own tests.
    db.connection()
        .execute("UPDATE users SET must_change_password = 0", [])
        .unwrap();
    Setup {
        _dir: dir,
        context: CommandContext::new(Some(db), Authenticator::new(HASHER), licensed),
    }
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

fn login_with(s: &mut Setup, username: &str, password: &str, now: Moment) {
    commands::login(
        &mut s.context,
        LoginRequest {
            username: username.to_owned(),
            password: Secret::new(password),
        },
        now,
    )
    .unwrap();
}

fn login(s: &mut Setup, username: &str, now: Moment) {
    login_with(s, username, PASSWORD, now);
}

fn db(s: &mut Setup) -> &mut Database {
    s.context.database_mut().unwrap()
}

fn count(s: &mut Setup, sql: &str) -> i64 {
    db(s).connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn audit_count(s: &mut Setup) -> i64 {
    count(s, "SELECT count(*) FROM audit_log")
}

fn user_id(s: &mut Setup, username: &str) -> i64 {
    db(s)
        .connection()
        .query_row(
            "SELECT id FROM users WHERE username = ?1",
            [username],
            |r| r.get(0),
        )
        .unwrap()
}

fn role_of(s: &mut Setup, username: &str) -> String {
    db(s)
        .connection()
        .query_row(
            "SELECT roles.key FROM users JOIN roles ON roles.id = users.role_id \
             WHERE username = ?1",
            [username],
            |r| r.get(0),
        )
        .unwrap()
}

fn all_dates() -> ListAuditLogRequest {
    ListAuditLogRequest {
        from: String::new(),
        to: String::new(),
        page: 1,
    }
}

fn outcome<T>(result: Result<T, CommandError>) -> Option<CommandErrorKind> {
    result.err().map(|error| error.kind)
}

/// Calls every M1-13 command once and returns each one's error kind, or
/// `None` where it succeeded. The changes target the Treasurer's account; a
/// refusal by the guard comes before the service looks.
fn every_command(s: &mut Setup, now: Moment) -> Vec<(&'static str, Option<CommandErrorKind>)> {
    let treasurer = user_id(s, "treasurer");
    let c = &mut s.context;
    vec![
        ("list_users", outcome(commands::list_users(c, now))),
        (
            "create_user",
            outcome(commands::create_user(
                c,
                CreateUserRequest {
                    username: format!("new{}", now.utc.timestamp_micros()),
                    full_name: "New Synthetic Person".into(),
                    role: "treasurer".into(),
                },
                now,
            )),
        ),
        (
            "change_user_role",
            outcome(commands::change_user_role(
                c,
                ChangeUserRoleRequest {
                    id: treasurer,
                    role: "treasurer".into(),
                },
                now,
            )),
        ),
        (
            "reset_user_password",
            outcome(commands::reset_user_password(
                c,
                UserIdRequest { id: treasurer },
                now,
            )),
        ),
        (
            "deactivate_user",
            outcome(commands::deactivate_user(c, UserIdRequest { id: -1 }, now)),
        ),
        (
            "list_audit_log",
            outcome(commands::list_audit_log(c, all_dates(), now)),
        ),
        ("get_about", outcome(commands::get_about(c, now))),
    ]
}

#[test]
fn without_a_session_every_new_command_is_refused() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let before = audit_count(&mut s);
        for (command, outcome) in every_command(&mut s, Moment::now()) {
            assert_eq!(
                outcome,
                Some(CommandErrorKind::NotSignedIn),
                "{name} {command}"
            );
        }
        assert_eq!(audit_count(&mut s), before, "{name}");
    }
}

#[test]
fn each_role_reaches_exactly_the_commands_the_matrix_allows_even_with_the_ui_bypassed() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        for (username, role) in [
            ("encoder", Role::Encoder),
            ("viewer", Role::Viewer),
            ("treasurer", Role::Treasurer),
            ("admin", Role::Administrator),
        ] {
            let now = Moment::now();
            login(&mut s, username, now);
            let users_before = count(&mut s, "SELECT count(*) FROM users");
            for (command, outcome) in every_command(&mut s, now) {
                let allowed = match command {
                    "get_about" => true,
                    "list_audit_log" => matches!(role, Role::Administrator | Role::Treasurer),
                    _ => role == Role::Administrator,
                };
                let expected = if !allowed {
                    Some(CommandErrorKind::PermissionDenied)
                } else if command == "deactivate_user" {
                    // Allowed, but there is no account -1.
                    Some(CommandErrorKind::Failed)
                } else {
                    None
                };
                assert_eq!(outcome, expected, "{name} {role:?} {command}");
            }
            if role != Role::Administrator {
                assert_eq!(
                    count(&mut s, "SELECT count(*) FROM users"),
                    users_before,
                    "{name} {role:?}"
                );
            }
            if s.context.database_mut().is_some() && role != Role::Administrator {
                commands::logout(&mut s.context, now).unwrap();
            }
        }
        assert!(
            db(&mut s)
                .verify_audit_chain()
                .unwrap()
                .status()
                .is_intact(),
            "{name}"
        );
    }
}

#[test]
fn encoder_and_viewer_are_refused_even_with_the_ui_bypassed() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);
    let treasurer = user_id(&mut s, "treasurer");
    let users_before = count(&mut s, "SELECT count(*) FROM users");
    let audit_before = audit_count(&mut s);
    for role in ["encoder", "viewer", "auditor", ""] {
        let error = commands::create_user(
            &mut s.context,
            CreateUserRequest {
                username: "someone".into(),
                full_name: "Synthetic Person".into(),
                role: role.into(),
            },
            now,
        )
        .unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Failed, "{role}");
        let error = commands::change_user_role(
            &mut s.context,
            ChangeUserRoleRequest {
                id: treasurer,
                role: role.into(),
            },
            now,
        )
        .unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Failed, "{role}");
    }
    let error = commands::create_user(
        &mut s.context,
        CreateUserRequest {
            username: "someone".into(),
            full_name: "Synthetic Person".into(),
            role: "encoder".into(),
        },
        now,
    )
    .unwrap_err();
    assert!(
        error.message.contains("cannot be given to an account"),
        "{}",
        error.message
    );
    assert_eq!(count(&mut s, "SELECT count(*) FROM users"), users_before);
    assert_eq!(audit_count(&mut s), audit_before);
    assert_eq!(role_of(&mut s, "treasurer"), "treasurer");

    // The list offers only the two assignable roles.
    let users = commands::list_users(&mut s.context, now).unwrap();
    let roles: Vec<&str> = users.roles.iter().map(|role| role.key.as_str()).collect();
    assert_eq!(roles, ["administrator", "treasurer"]);
}

#[test]
fn creating_an_account_gives_a_temporary_password_that_must_be_changed() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);
    let created = commands::create_user(
        &mut s.context,
        CreateUserRequest {
            username: "maria".into(),
            full_name: "Maria Synthetic".into(),
            role: "treasurer".into(),
        },
        now,
    )
    .unwrap();
    assert_eq!(created.username, "maria");
    assert_eq!(created.recovery_code, None);
    let temporary = created.temporary_password.clone().unwrap();
    assert!(!format!("{created:?}").contains(&temporary));
    let row = created
        .users
        .users
        .iter()
        .find(|user| user.username == "maria")
        .unwrap();
    assert_eq!(row.status, "Must change password");
    let audit: String = db(&mut s)
        .connection()
        .query_row(
            "SELECT group_concat(coalesce(before_json, '') || coalesce(after_json, ''), '') \
             FROM audit_log",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!audit.contains(&temporary));

    // A new Administrator also gets a recovery code to print.
    let created = commands::create_user(
        &mut s.context,
        CreateUserRequest {
            username: "admin2".into(),
            full_name: "Second Admin".into(),
            role: "administrator".into(),
        },
        now,
    )
    .unwrap();
    assert!(created.recovery_code.is_some());
    assert!(created.temporary_password.is_some());

    commands::logout(&mut s.context, now).unwrap();
    login_with(&mut s, "maria", &temporary, now);
    assert_eq!(
        outcome(commands::get_about(&mut s.context, now)),
        Some(CommandErrorKind::PasswordChangeRequired)
    );
}

/// Every row of every table except the account tables, the audit log and
/// the audit chain head, as text.
fn records_outside_the_accounts(s: &mut Setup) -> Vec<String> {
    let connection = db(s).connection();
    let tables: Vec<String> = connection
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name NOT IN ('users', 'sessions', 'audit_log') \
             AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let mut rows = Vec::new();
    for table in tables {
        let filter = if table == "settings" {
            " WHERE key <> 'audit.chain_head'"
        } else {
            ""
        };
        let mut statement = connection
            .prepare(&format!("SELECT * FROM \"{table}\"{filter}"))
            .unwrap();
        let columns = statement.column_count();
        let mut query = statement.query([]).unwrap();
        while let Some(row) = query.next().unwrap() {
            let mut text = format!("{table}:");
            for column in 0..columns {
                let value = match row.get_ref(column).unwrap() {
                    ValueRef::Null => "NULL".to_owned(),
                    ValueRef::Integer(n) => n.to_string(),
                    ValueRef::Real(n) => n.to_string(),
                    ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                    ValueRef::Blob(b) => format!("{b:?}"),
                };
                text.push_str(&value);
                text.push('|');
            }
            rows.push(text);
        }
    }
    rows.sort();
    rows
}

#[test]
fn a_password_reset_changes_no_financial_record() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    // The Treasurer sets up financial records.
    login(&mut s, "treasurer", now);
    commands::create_fiscal_year(&mut s.context, CreateFiscalYearRequest { year: 2026 }, now)
        .unwrap();
    commands::load_fund_template(&mut s.context, now).unwrap();
    commands::load_account_seed(&mut s.context, now).unwrap();
    commands::logout(&mut s.context, now).unwrap();
    assert!(count(&mut s, "SELECT count(*) FROM funds") > 0);
    assert!(count(&mut s, "SELECT count(*) FROM accounts") > 0);
    assert!(count(&mut s, "SELECT count(*) FROM accounting_periods") > 0);

    login(&mut s, "admin", now);
    let records_before = records_outside_the_accounts(&mut s);
    let users_before = count(&mut s, "SELECT count(*) FROM users");
    let audit_before = audit_count(&mut s);
    let treasurer = user_id(&mut s, "treasurer");
    let result =
        commands::reset_user_password(&mut s.context, UserIdRequest { id: treasurer }, now)
            .unwrap();
    let temporary = result.temporary_password.clone().unwrap();
    assert_eq!(result.username, "treasurer");

    assert_eq!(records_outside_the_accounts(&mut s), records_before);
    assert_eq!(count(&mut s, "SELECT count(*) FROM users"), users_before);
    let new_actions: Vec<String> = db(&mut s)
        .connection()
        .prepare("SELECT action FROM audit_log WHERE id > ?1 ORDER BY id")
        .unwrap()
        .query_map([audit_before], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(new_actions, ["users.password_reset"]);
    let audit: String = db(&mut s)
        .connection()
        .query_row(
            "SELECT group_concat(coalesce(before_json, '') || coalesce(after_json, ''), '') \
             FROM audit_log",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!audit.contains(&temporary));

    // The Treasurer logs in with the temporary password and must change it
    // first; the financial records are all still there.
    commands::logout(&mut s.context, now).unwrap();
    login_with(&mut s, "treasurer", &temporary, now);
    assert_eq!(
        outcome(commands::list_funds(&mut s.context, now)),
        Some(CommandErrorKind::PasswordChangeRequired)
    );
    commands::change_password(
        &mut s.context,
        commands::ChangePasswordRequest {
            current_password: Secret::new(temporary.as_str()),
            new_password: Secret::new("a-new-synthetic-password"),
        },
        now,
    )
    .unwrap();
    assert!(
        !commands::list_funds(&mut s.context, now)
            .unwrap()
            .funds
            .is_empty()
    );
}

#[test]
fn the_users_list_says_what_the_administrator_may_do_to_each_account() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);
    commands::create_user(
        &mut s.context,
        CreateUserRequest {
            username: "admin2".into(),
            full_name: "Second Admin".into(),
            role: "administrator".into(),
        },
        now,
    )
    .unwrap();
    let viewer = user_id(&mut s, "viewer");
    commands::deactivate_user(&mut s.context, UserIdRequest { id: viewer }, now).unwrap();
    let users = commands::list_users(&mut s.context, now).unwrap();
    let flags = |username: &str| {
        let user = users
            .users
            .iter()
            .find(|user| user.username == username)
            .unwrap();
        (
            user.is_you,
            user.can_reset_password,
            user.can_change_role,
            user.can_deactivate,
            user.status.as_str(),
        )
    };
    assert_eq!(flags("admin"), (true, false, false, false, "Active"));
    assert_eq!(
        flags("admin2"),
        (false, false, true, true, "Must change password")
    );
    assert_eq!(flags("treasurer"), (false, true, true, true, "Active"));
    assert_eq!(flags("encoder"), (false, true, true, true, "Active"));
    assert_eq!(flags("viewer"), (false, false, false, false, "Deactivated"));
    assert_eq!(users.users.last().unwrap().username, "viewer");
}

#[test]
fn the_audit_log_is_readable_in_a_read_only_session_and_writes_nothing() {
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
    let before = audit_count(&mut s);
    let log = commands::list_audit_log(&mut s.context, all_dates(), now).unwrap();
    assert!(!log.chain_intact);
    assert!(log.chain_status.contains("failed its tamper check"));
    assert!(!log.entries.is_empty());
    assert!(log.entries.windows(2).all(|pair| pair[0].id > pair[1].id));
    assert_eq!(audit_count(&mut s), before);
}

#[test]
fn the_audit_log_formats_entries_and_checks_its_dates() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);
    let log = commands::list_audit_log(&mut s.context, all_dates(), now).unwrap();
    assert!(log.chain_intact);
    assert_eq!(log.page, 1);
    let first_create = log
        .entries
        .iter()
        .rev()
        .find(|entry| entry.action == "users.create")
        .unwrap();
    assert_eq!(first_create.user, "System");
    assert!(first_create.record.starts_with("user "));
    assert_eq!(first_create.when.len(), "2026-01-01 00:00:00".len());
    assert!(
        first_create
            .fields
            .iter()
            .any(|field| field.name == "username" && field.after == "admin")
    );

    let today = treasurer_core::today_ph().format("%Y-%m-%d").to_string();
    let filtered = commands::list_audit_log(
        &mut s.context,
        ListAuditLogRequest {
            from: today.clone(),
            to: today,
            page: 1,
        },
        now,
    )
    .unwrap();
    assert_eq!(filtered.total, log.total);
    for (from, to) in [
        ("2026-13-01", ""),
        ("", "yesterday"),
        ("2026-05-02", "2026-05-01"),
    ] {
        let error = commands::list_audit_log(
            &mut s.context,
            ListAuditLogRequest {
                from: from.into(),
                to: to.into(),
                page: 1,
            },
            now,
        )
        .unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Failed, "{from} {to}");
    }
}

#[test]
fn about_shows_the_app_version_from_the_shell_configuration() {
    let mut s = setup(Entitlements::platform_only());
    let now = Moment::now();
    login(&mut s, "viewer", now);
    let about = commands::get_about(&mut s.context, now).unwrap();
    assert_eq!(about.app_name, "Barangay Treasurer Dashboard");
    assert!(about.license.contains("not for sale"));
    let config = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/tauri.conf.json"),
    )
    .unwrap();
    assert!(
        config.contains(&format!("\"version\": \"{}\"", about.version)),
        "the shell and the crates must share the version"
    );
}
