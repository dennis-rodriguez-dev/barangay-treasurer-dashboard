//! Login, lockout, sessions, auto-lock, password changes and recovery codes
//! (M1-05). Time is passed in, so nothing sleeps. Synthetic data, temporary
//! folders, in-memory key, and a fast Argon2 cost (the standard cost is
//! tested in treasurer-core).

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::time::Duration;

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment, RecoveryCode};
use treasurer_core::{CoreError, Role};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, EndReason, MemoryKeyProvider, Migrator,
    NewUser, SAFETY_COPY_FOLDER, StorageError, close_stale_sessions,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const ADMIN_PASSWORD: &str = "synthetic-admin-pass";
const TREASURER_PASSWORD: &str = "synthetic-treasurer-pass";
const WRONG: &str = "not-the-password";

struct Setup {
    _dir: TempDir,
    path: PathBuf,
    keys: MemoryKeyProvider,
    db: Database,
    auth: Authenticator,
    recovery_code: RecoveryCode,
    treasurer_id: i64,
}

fn setup() -> Setup {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(DATABASE_FILE_NAME);
    let keys = MemoryKeyProvider::new();
    let mut db = Database::open_or_create(&path, &keys).unwrap().database;
    Migrator::shipped()
        .run(&mut db, &dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    let admin =
        create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", ADMIN_PASSWORD).unwrap();
    let actor = Actor {
        user_id: admin.user.id,
        role: Role::Administrator,
    };
    let treasurer = create_user(
        &mut db,
        &HASHER,
        &actor,
        &NewUser {
            username: "treasurer",
            full_name: "Tess Treasurer",
            role: Role::Treasurer,
            password: TREASURER_PASSWORD,
        },
    )
    .unwrap();
    Setup {
        _dir: dir,
        path,
        keys,
        db,
        auth: Authenticator::new(HASHER),
        recovery_code: admin.recovery_code.unwrap(),
        treasurer_id: treasurer.user.id,
    }
}

fn later(start: Moment, seconds: u64) -> Moment {
    start.later(Duration::from_secs(seconds))
}

fn count(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn actions_since(db: &Database, after_id: i64) -> Vec<String> {
    let mut st = db
        .connection()
        .prepare("SELECT action FROM audit_log WHERE id > ?1 ORDER BY id")
        .unwrap();
    st.query_map([after_id], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn last_audit_id(db: &Database) -> i64 {
    count(db, "SELECT coalesce(max(id), 0) FROM audit_log")
}

fn failed_attempts(db: &Database, user_id: i64) -> i64 {
    db.connection()
        .query_row(
            "SELECT failed_attempts FROM users WHERE id = ?1",
            [user_id],
            |r| r.get(0),
        )
        .unwrap()
}

// ----- Login ----------------------------------------------------------------

#[test]
fn a_correct_login_opens_a_session_stored_only_by_its_hash() {
    let mut s = setup();
    let mark = last_audit_id(&s.db);
    let session = s
        .auth
        .login(&mut s.db, "TREASURER", TREASURER_PASSWORD, Moment::now())
        .unwrap();
    assert_eq!(session.user().id, s.treasurer_id, "usernames ignore case");
    assert_eq!(session.role(), Role::Treasurer);
    assert!(!session.is_read_only());
    assert!(session.must_change_password(), "made by an Administrator");

    let (id, user_id, ended): (String, i64, Option<String>) =
        s.db.connection()
            .query_row("SELECT id, user_id, ended_at FROM sessions", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
    assert_eq!(id, session.id());
    assert_eq!(id.len(), 64);
    assert_eq!((user_id, ended), (s.treasurer_id, None));
    assert_eq!(actions_since(&s.db, mark), ["auth.login"]);
    let last_login: Option<String> =
        s.db.connection()
            .query_row(
                "SELECT last_login_at FROM users WHERE id = ?1",
                [s.treasurer_id],
                |r| r.get(0),
            )
            .unwrap();
    assert!(last_login.is_some());
}

#[test]
fn unknown_user_wrong_password_and_deactivated_get_the_same_message() {
    let mut s = setup();
    let unknown = s
        .auth
        .login(&mut s.db, "nobody", TREASURER_PASSWORD, Moment::now())
        .unwrap_err();
    let wrong = s
        .auth
        .login(&mut s.db, "treasurer", WRONG, Moment::now())
        .unwrap_err();
    assert_eq!(
        unknown.to_string(),
        "The username or password is incorrect."
    );
    assert_eq!(wrong.to_string(), unknown.to_string());
}

#[test]
fn an_unknown_username_is_audited_without_the_typed_text() {
    let mut s = setup();
    let mark = last_audit_id(&s.db);
    let typed = "maybe-someones-password";
    s.auth
        .login(&mut s.db, typed, WRONG, Moment::now())
        .unwrap_err();
    let (user_id, entity_id, after): (Option<i64>, Option<String>, String) =
        s.db.connection()
            .query_row(
                "SELECT user_id, entity_id, after_json FROM audit_log WHERE id = ?1",
                [mark + 1],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
    assert_eq!((user_id, entity_id), (None, None));
    assert_eq!(after, r#"{"reason":"unknown_username"}"#);
    let all: String =
        s.db.connection()
            .query_row(
                "SELECT group_concat(coalesce(after_json, ''), ' ') FROM audit_log",
                [],
                |r| r.get(0),
            )
            .unwrap();
    assert!(!all.contains(typed));
}

// ----- Lockout --------------------------------------------------------------

#[test]
fn five_failures_lock_the_account_for_five_minutes() {
    let mut s = setup();
    let start = Moment::now();
    let mark = last_audit_id(&s.db);
    for attempt in 1..=4 {
        let error = s
            .auth
            .login(&mut s.db, "treasurer", WRONG, start)
            .unwrap_err();
        assert!(matches!(error, StorageError::LoginFailed), "{error:?}");
        assert_eq!(failed_attempts(&s.db, s.treasurer_id), attempt);
    }
    let fifth = s
        .auth
        .login(&mut s.db, "treasurer", WRONG, start)
        .unwrap_err();
    assert!(
        matches!(fifth, StorageError::AccountLocked { minutes: 5 }),
        "{fifth:?}"
    );

    // While locked, even the right password is refused.
    let refused = s
        .auth
        .login(
            &mut s.db,
            "treasurer",
            TREASURER_PASSWORD,
            later(start, 299),
        )
        .unwrap_err();
    assert!(
        matches!(refused, StorageError::AccountLocked { minutes: 1 }),
        "{refused:?}"
    );

    // After five minutes the right password works and the count is reset.
    s.auth
        .login(
            &mut s.db,
            "treasurer",
            TREASURER_PASSWORD,
            later(start, 300),
        )
        .unwrap();
    assert_eq!(failed_attempts(&s.db, s.treasurer_id), 0);
    let locked_until: Option<String> =
        s.db.connection()
            .query_row(
                "SELECT locked_until FROM users WHERE id = ?1",
                [s.treasurer_id],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(locked_until, None);

    assert_eq!(
        actions_since(&s.db, mark),
        [
            "auth.login_failed",
            "auth.login_failed",
            "auth.login_failed",
            "auth.login_failed",
            "auth.login_failed",
            "auth.locked_out",
            "auth.login_refused",
            "auth.login",
        ]
    );
}

#[test]
fn a_successful_login_resets_the_count() {
    let mut s = setup();
    let now = Moment::now();
    for _ in 0..4 {
        s.auth
            .login(&mut s.db, "treasurer", WRONG, now)
            .unwrap_err();
    }
    s.auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, now)
        .unwrap();
    assert_eq!(failed_attempts(&s.db, s.treasurer_id), 0);
    // Four more failures still do not lock.
    for _ in 0..4 {
        let error = s
            .auth
            .login(&mut s.db, "treasurer", WRONG, now)
            .unwrap_err();
        assert!(matches!(error, StorageError::LoginFailed), "{error:?}");
    }
}

#[test]
fn a_deactivated_account_cannot_log_in_and_does_not_count_failures() {
    let mut s = setup();
    let admin = Actor {
        user_id: 1,
        role: Role::Administrator,
    };
    treasurer_storage::users::deactivate(&mut s.db, &admin, s.treasurer_id).unwrap();
    let error = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, Moment::now())
        .unwrap_err();
    assert!(matches!(error, StorageError::LoginFailed), "{error:?}");
    assert_eq!(failed_attempts(&s.db, s.treasurer_id), 0);
}

// ----- Sessions -------------------------------------------------------------

fn end_reason(db: &Database, session_id: &str) -> Option<String> {
    db.connection()
        .query_row(
            "SELECT end_reason FROM sessions WHERE id = ?1",
            [session_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn logout_lock_and_timeout_end_the_session_with_their_reason() {
    let mut s = setup();
    for (reason, key, action) in [
        (EndReason::Logout, "logout", "auth.logout"),
        (EndReason::Locked, "locked", "auth.lock"),
        (EndReason::Timeout, "timeout", "auth.timeout"),
    ] {
        let now = Moment::now();
        let session = s
            .auth
            .login(&mut s.db, "admin", ADMIN_PASSWORD, now)
            .unwrap();
        let id = session.id();
        let mark = last_audit_id(&s.db);
        s.auth
            .end_session(&mut s.db, session, reason, later(now, 5))
            .unwrap();
        assert_eq!(end_reason(&s.db, &id).as_deref(), Some(key));
        assert_eq!(actions_since(&s.db, mark), [action]);
    }
}

#[test]
fn a_new_login_replaces_the_open_session() {
    let mut s = setup();
    let first = s
        .auth
        .login(&mut s.db, "admin", ADMIN_PASSWORD, Moment::now())
        .unwrap();
    let mark = last_audit_id(&s.db);
    let second = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, Moment::now())
        .unwrap();
    assert_eq!(end_reason(&s.db, &first.id()).as_deref(), Some("replaced"));
    assert_eq!(end_reason(&s.db, &second.id()), None);
    assert_eq!(
        count(
            &s.db,
            "SELECT count(*) FROM sessions WHERE ended_at IS NULL"
        ),
        1
    );
    assert_eq!(
        actions_since(&s.db, mark),
        ["auth.session_closed", "auth.login"]
    );
    // Ending the replaced session later records nothing more.
    let mark = last_audit_id(&s.db);
    s.auth
        .end_session(&mut s.db, first, EndReason::Logout, Moment::now())
        .unwrap();
    assert_eq!(last_audit_id(&s.db), mark);
}

#[test]
fn auto_lock_defaults_to_ten_minutes_and_activity_postpones_it() {
    let mut s = setup();
    let start = Moment::now();
    let mut session = s
        .auth
        .login(&mut s.db, "admin", ADMIN_PASSWORD, start)
        .unwrap();
    assert_eq!(session.idle_timer().timeout(), Duration::from_secs(600));
    assert!(!session.is_idle_expired(later(start, 599)));
    session.touch(later(start, 500));
    assert!(!session.is_idle_expired(later(start, 1099)));
    assert!(session.is_idle_expired(later(start, 1100)));
}

#[test]
fn auto_lock_follows_the_setting() {
    let mut s = setup();
    s.db.connection()
        .execute(
            "INSERT INTO settings (key, value, updated_at) \
             VALUES ('security.auto_lock_minutes', '3', '2026-12-18T00:00:00Z')",
            [],
        )
        .unwrap();
    let start = Moment::now();
    let session = s
        .auth
        .login(&mut s.db, "admin", ADMIN_PASSWORD, start)
        .unwrap();
    assert_eq!(session.idle_timer().timeout(), Duration::from_secs(180));
    assert!(session.is_idle_expired(later(start, 180)));
}

#[test]
fn sessions_left_open_are_closed_at_the_next_start() {
    let mut s = setup();
    let session = s
        .auth
        .login(&mut s.db, "admin", ADMIN_PASSWORD, Moment::now())
        .unwrap();
    let id = session.id();
    // The app stops without logging out (power cut): reopen the database.
    drop(session);
    let Setup { db, path, keys, .. } = &mut s;
    std::mem::replace(db, Database::open_or_create(path, keys).unwrap().database)
        .close()
        .unwrap();
    s.db.verify_audit_chain().unwrap();
    let mark = last_audit_id(&s.db);
    assert_eq!(
        close_stale_sessions(&mut s.db, chrono::Utc::now()).unwrap(),
        1
    );
    assert_eq!(end_reason(&s.db, &id).as_deref(), Some("timeout"));
    assert_eq!(actions_since(&s.db, mark), ["auth.session_closed"]);
    assert_eq!(
        close_stale_sessions(&mut s.db, chrono::Utc::now()).unwrap(),
        0
    );
}

// ----- Password changes -----------------------------------------------------

#[test]
fn changing_the_password_needs_the_current_one_and_clears_the_change_flag() {
    let mut s = setup();
    let now = Moment::now();
    let mut session = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, now)
        .unwrap();
    let error = s
        .auth
        .change_password(&mut s.db, &mut session, WRONG, "new-synthetic-pass", now)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::CurrentPasswordWrong),
        "{error:?}"
    );
    assert_eq!(failed_attempts(&s.db, s.treasurer_id), 1);

    let error = s
        .auth
        .change_password(&mut s.db, &mut session, TREASURER_PASSWORD, "short", now)
        .unwrap_err();
    assert!(
        matches!(
            error,
            StorageError::Rule(CoreError::PasswordTooShort { min: 8 })
        ),
        "{error:?}"
    );
    let error = s
        .auth
        .change_password(
            &mut s.db,
            &mut session,
            TREASURER_PASSWORD,
            TREASURER_PASSWORD,
            now,
        )
        .unwrap_err();
    assert!(
        matches!(error, StorageError::Rule(CoreError::PasswordUnchanged)),
        "{error:?}"
    );

    let mark = last_audit_id(&s.db);
    s.auth
        .change_password(
            &mut s.db,
            &mut session,
            TREASURER_PASSWORD,
            "new-synthetic-pass",
            now,
        )
        .unwrap();
    assert!(!session.must_change_password());
    assert_eq!(actions_since(&s.db, mark), ["auth.password_changed"]);
    assert_eq!(failed_attempts(&s.db, s.treasurer_id), 0);

    s.auth
        .end_session(&mut s.db, session, EndReason::Logout, now)
        .unwrap();
    s.auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, now)
        .unwrap_err();
    let session = s
        .auth
        .login(&mut s.db, "treasurer", "new-synthetic-pass", now)
        .unwrap();
    assert!(!session.must_change_password());
}

#[test]
fn five_wrong_current_passwords_lock_the_account_and_end_the_session() {
    let mut s = setup();
    let now = Moment::now();
    let mut session = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, now)
        .unwrap();
    for _ in 0..4 {
        s.auth
            .change_password(&mut s.db, &mut session, WRONG, "new-synthetic-pass", now)
            .unwrap_err();
    }
    let error = s
        .auth
        .change_password(&mut s.db, &mut session, WRONG, "new-synthetic-pass", now)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::AccountLocked { .. }),
        "{error:?}"
    );
    assert!(session.has_ended(now));
    assert_eq!(end_reason(&s.db, &session.id()).as_deref(), Some("locked"));
    let error = s
        .auth
        .change_password(
            &mut s.db,
            &mut session,
            TREASURER_PASSWORD,
            "new-synthetic-pass",
            now,
        )
        .unwrap_err();
    assert!(matches!(error, StorageError::SessionEnded), "{error:?}");
}

#[test]
fn a_session_past_its_auto_lock_cannot_change_the_password() {
    let mut s = setup();
    let now = Moment::now();
    let mut session = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, now)
        .unwrap();
    let error = s
        .auth
        .change_password(
            &mut s.db,
            &mut session,
            TREASURER_PASSWORD,
            "new-synthetic-pass",
            later(now, 600),
        )
        .unwrap_err();
    assert!(matches!(error, StorageError::SessionEnded), "{error:?}");
}

// ----- Recovery codes -------------------------------------------------------

#[test]
fn the_recovery_code_resets_an_administrator_password_once() {
    let mut s = setup();
    let now = Moment::now();
    let printed = s.recovery_code.for_printing();
    let mark = last_audit_id(&s.db);
    let new_code = s
        .auth
        .reset_with_recovery_code(
            &mut s.db,
            "admin",
            &printed.to_lowercase(),
            "brand-new-admin-pass",
            now,
        )
        .unwrap();
    assert_ne!(new_code, s.recovery_code);
    assert_eq!(
        actions_since(&s.db, mark),
        ["auth.recovery_used", "auth.recovery_issued"]
    );
    s.auth
        .login(&mut s.db, "admin", "brand-new-admin-pass", now)
        .unwrap();

    // The old code is used up; the new one works.
    let error = s
        .auth
        .reset_with_recovery_code(&mut s.db, "admin", &printed, "another-admin-pass", now)
        .unwrap_err();
    assert!(matches!(error, StorageError::RecoveryFailed), "{error:?}");
    s.auth
        .reset_with_recovery_code(
            &mut s.db,
            "admin",
            new_code.as_str(),
            "another-admin-pass",
            now,
        )
        .unwrap();
}

#[test]
fn only_active_administrators_can_use_a_recovery_code() {
    let mut s = setup();
    let error = s
        .auth
        .reset_with_recovery_code(
            &mut s.db,
            "treasurer",
            s.recovery_code.as_str(),
            "brand-new-pass",
            Moment::now(),
        )
        .unwrap_err();
    assert!(matches!(error, StorageError::RecoveryFailed), "{error:?}");
    let error = s
        .auth
        .reset_with_recovery_code(
            &mut s.db,
            "nobody",
            s.recovery_code.as_str(),
            "brand-new-pass",
            Moment::now(),
        )
        .unwrap_err();
    assert!(matches!(error, StorageError::RecoveryFailed), "{error:?}");
}

#[test]
fn wrong_recovery_codes_count_toward_the_lockout() {
    let mut s = setup();
    let now = Moment::now();
    for _ in 0..4 {
        let error = s
            .auth
            .reset_with_recovery_code(
                &mut s.db,
                "admin",
                "AAAAA-AAAAA-AAAAA-AAAAA",
                "brand-new-pass",
                now,
            )
            .unwrap_err();
        assert!(matches!(error, StorageError::RecoveryFailed), "{error:?}");
    }
    // Badly typed codes count too.
    let error = s
        .auth
        .reset_with_recovery_code(&mut s.db, "admin", "not a code", "brand-new-pass", now)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::AccountLocked { .. }),
        "{error:?}"
    );
    let error = s
        .auth
        .reset_with_recovery_code(
            &mut s.db,
            "admin",
            s.recovery_code.as_str(),
            "brand-new-pass",
            now,
        )
        .unwrap_err();
    assert!(
        matches!(error, StorageError::AccountLocked { .. }),
        "{error:?}"
    );
}

// ----- Hash upgrade -----------------------------------------------------------

#[test]
fn an_older_hash_cost_is_upgraded_at_the_next_login() {
    let mut s = setup();
    let stronger = CredentialHasher::with_cost(HashCost {
        memory_kib: 512,
        iterations: 2,
        parallelism: 1,
    });
    let mut auth = Authenticator::new(stronger);
    auth.login(&mut s.db, "admin", ADMIN_PASSWORD, Moment::now())
        .unwrap();
    let (hash, after): (String, String) =
        s.db.connection()
            .query_row(
                "SELECT password_hash, (SELECT after_json FROM audit_log ORDER BY id DESC LIMIT 1) \
             FROM users WHERE username = 'admin'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert!(hash.starts_with("$argon2id$v=19$m=512,t=2,p=1$"), "{hash}");
    assert_eq!(after, r#"{"hash_upgraded":true}"#);
    assert!(!stronger.needs_upgrade(&hash));
    auth.login(&mut s.db, "admin", ADMIN_PASSWORD, Moment::now())
        .unwrap();
}

// ----- Audit ----------------------------------------------------------------

#[test]
fn no_audit_entry_contains_a_secret_and_the_chain_still_verifies() {
    let mut s = setup();
    let now = Moment::now();
    s.auth
        .login(&mut s.db, "treasurer", WRONG, now)
        .unwrap_err();
    let mut session = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, now)
        .unwrap();
    let session_id = session.id();
    s.auth
        .change_password(
            &mut s.db,
            &mut session,
            TREASURER_PASSWORD,
            "new-synthetic-pass",
            now,
        )
        .unwrap();
    s.auth
        .end_session(&mut s.db, session, EndReason::Logout, now)
        .unwrap();
    let new_code = s
        .auth
        .reset_with_recovery_code(
            &mut s.db,
            "admin",
            s.recovery_code.as_str(),
            "brand-new-admin-pass",
            now,
        )
        .unwrap();

    let all: String =
        s.db.connection()
            .query_row(
                "SELECT group_concat(action || ' ' || coalesce(entity_id, '') || ' ' || \
             coalesce(before_json, '') || ' ' || coalesce(after_json, ''), char(10)) \
             FROM audit_log",
                [],
                |r| r.get(0),
            )
            .unwrap();
    for secret in [
        ADMIN_PASSWORD,
        TREASURER_PASSWORD,
        WRONG,
        "new-synthetic-pass",
        "brand-new-admin-pass",
        s.recovery_code.as_str(),
        new_code.as_str(),
        session_id.as_str(),
        "$argon2",
    ] {
        assert!(!all.contains(secret), "audit log contains {secret}");
    }
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

// ----- Broken audit chain: read-only login ----------------------------------

fn break_the_chain(s: &mut Setup) {
    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn with_a_broken_chain_login_works_read_only_and_writes_nothing() {
    let mut s = setup();
    break_the_chain(&mut s);
    let audit = count(&s.db, "SELECT count(*) FROM audit_log");
    let sessions = count(&s.db, "SELECT count(*) FROM sessions");

    let error = s
        .auth
        .login(&mut s.db, "nobody", WRONG, Moment::now())
        .unwrap_err();
    assert!(matches!(error, StorageError::LoginFailed), "{error:?}");
    let session = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, Moment::now())
        .unwrap();
    assert!(session.is_read_only());
    s.auth
        .end_session(&mut s.db, session, EndReason::Logout, Moment::now())
        .unwrap();

    assert_eq!(count(&s.db, "SELECT count(*) FROM audit_log"), audit);
    assert_eq!(count(&s.db, "SELECT count(*) FROM sessions"), sessions);
}

#[test]
fn with_a_broken_chain_failures_are_counted_in_memory() {
    let mut s = setup();
    break_the_chain(&mut s);
    let start = Moment::now();
    for _ in 0..4 {
        let error = s
            .auth
            .login(&mut s.db, "treasurer", WRONG, start)
            .unwrap_err();
        assert!(matches!(error, StorageError::LoginFailed), "{error:?}");
    }
    let error = s
        .auth
        .login(&mut s.db, "treasurer", WRONG, start)
        .unwrap_err();
    assert!(
        matches!(error, StorageError::AccountLocked { .. }),
        "{error:?}"
    );
    let error = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, later(start, 60))
        .unwrap_err();
    assert!(
        matches!(error, StorageError::AccountLocked { .. }),
        "{error:?}"
    );
    assert_eq!(failed_attempts(&s.db, s.treasurer_id), 0, "nothing written");
    let session = s
        .auth
        .login(
            &mut s.db,
            "treasurer",
            TREASURER_PASSWORD,
            later(start, 300),
        )
        .unwrap();
    assert!(session.is_read_only());
}

#[test]
fn with_a_broken_chain_a_read_only_session_cannot_change_anything() {
    let mut s = setup();
    break_the_chain(&mut s);
    let now = Moment::now();
    let mut session = s
        .auth
        .login(&mut s.db, "treasurer", TREASURER_PASSWORD, now)
        .unwrap();
    let error = s
        .auth
        .change_password(
            &mut s.db,
            &mut session,
            TREASURER_PASSWORD,
            "new-synthetic-pass",
            now,
        )
        .unwrap_err();
    assert!(matches!(error, StorageError::AuditChainBroken), "{error:?}");
}
