//! The settings and fiscal year commands (M1-10, decision 0010) through the
//! command guard, exactly as the Tauri shell calls them: session, then
//! feature, then permission, then the service. Each rule runs with the
//! default entitlements and with every feature on. Synthetic data,
//! temporary folders and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{Edition, Entitlements, Feature, Role};
use treasurer_storage::commands::{
    self, CommandContext, CommandError, CommandErrorKind, CreateFiscalYearRequest, LoginRequest,
    SaveBarangayProfileRequest, SaveDisplayRequest, SaveNumberingRequest,
    SaveSecuritySettingsRequest, SaveSignatoriesRequest, Secret,
};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser,
    SAFETY_COPY_FOLDER,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-password";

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
}

/// One active user per role, none of whom must change the password.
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

fn db(s: &mut Setup) -> &mut Database {
    s.context.database_mut().unwrap()
}

fn count(s: &mut Setup, sql: &str) -> i64 {
    db(s).connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn audit_count(s: &mut Setup) -> i64 {
    count(s, "SELECT count(*) FROM audit_log")
}

fn profile() -> SaveBarangayProfileRequest {
    SaveBarangayProfileRequest {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Sample City".into(),
        province: "Sample Province".into(),
        region: "Region Sample".into(),
        address: String::new(),
        contact: String::new(),
    }
}

fn signatories() -> SaveSignatoriesRequest {
    SaveSignatoriesRequest {
        punong_barangay_name: "Pedro Sample".into(),
        treasurer_name: "Teresa Sample".into(),
    }
}

fn numbering() -> SaveNumberingRequest {
    SaveNumberingRequest {
        rcd_pattern: "RCD-{YYYY}-{SERIAL}".into(),
        rcd_serial_digits: "5".into(),
        dv_pattern: "{YYYY}-{MM}-{SERIAL}".into(),
        dv_serial_digits: "4".into(),
    }
}

fn display() -> SaveDisplayRequest {
    SaveDisplayRequest {
        text_size: "larger".into(),
    }
}

fn security() -> SaveSecuritySettingsRequest {
    SaveSecuritySettingsRequest {
        auto_lock_minutes: "15".into(),
    }
}

fn year(year: i32) -> CreateFiscalYearRequest {
    CreateFiscalYearRequest { year }
}

/// Calls every new command once and returns each one's error kind, or
/// `None` where it succeeded.
fn every_command(s: &mut Setup, now: Moment) -> Vec<(&'static str, Option<CommandErrorKind>)> {
    fn outcome<T>(result: Result<T, CommandError>) -> Option<CommandErrorKind> {
        result.err().map(|error| error.kind)
    }
    let c = &mut s.context;
    vec![
        ("get_settings", outcome(commands::get_settings(c, now))),
        (
            "save_barangay_profile",
            outcome(commands::save_barangay_profile(c, profile(), now)),
        ),
        (
            "save_signatories",
            outcome(commands::save_signatories(c, signatories(), now)),
        ),
        (
            "save_numbering",
            outcome(commands::save_numbering(c, numbering(), now)),
        ),
        (
            "save_display",
            outcome(commands::save_display(c, display(), now)),
        ),
        (
            "get_security_settings",
            outcome(commands::get_security_settings(c, now)),
        ),
        (
            "save_security_settings",
            outcome(commands::save_security_settings(c, security(), now)),
        ),
        (
            "list_fiscal_years",
            outcome(commands::list_fiscal_years(c, now)),
        ),
        (
            "create_fiscal_year",
            outcome(commands::create_fiscal_year(c, year(2026), now)),
        ),
    ]
}

const SETTINGS_COMMANDS: [&str; 7] = [
    "get_settings",
    "save_barangay_profile",
    "save_signatories",
    "save_numbering",
    "save_display",
    "get_security_settings",
    "save_security_settings",
];

#[test]
fn without_a_session_every_new_command_is_refused_and_nothing_is_written() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        let before = audit_count(&mut s);
        for (command, outcome) in every_command(&mut s, now) {
            assert_eq!(
                outcome,
                Some(CommandErrorKind::NotSignedIn),
                "{name} {command}"
            );
        }
        assert_eq!(audit_count(&mut s), before, "{name}");
        assert_eq!(
            count(&mut s, "SELECT count(*) FROM fiscal_years"),
            0,
            "{name}"
        );
    }
}

#[test]
fn only_the_administrator_manages_settings_and_only_the_treasurer_fiscal_years() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        for role in Role::ALL {
            let username = match role {
                Role::Administrator => "admin",
                Role::Treasurer => "treasurer",
                Role::Encoder => "encoder",
                Role::Viewer => "viewer",
            };
            let now = Moment::now();
            login(&mut s, username, now);
            for (command, outcome) in every_command(&mut s, now) {
                let allowed = if SETTINGS_COMMANDS.contains(&command) {
                    role == Role::Administrator
                } else {
                    role == Role::Treasurer
                };
                let expected = (!allowed).then_some(CommandErrorKind::PermissionDenied);
                assert_eq!(outcome, expected, "{name} {role:?} {command}");
            }
            commands::logout(&mut s.context, now).unwrap();
        }
        db(&mut s).verify_audit_chain().unwrap();
    }
}

#[test]
fn settings_stay_reachable_without_a_license_but_fiscal_years_do_not() {
    let mut s = setup(Entitlements::platform_only());
    let now = Moment::now();
    login(&mut s, "admin", now);
    for (command, outcome) in every_command(&mut s, now) {
        if SETTINGS_COMMANDS.contains(&command) {
            assert_eq!(outcome, None, "{command}");
        } else {
            assert_eq!(
                outcome,
                Some(CommandErrorKind::FeatureUnavailable),
                "{command}"
            );
        }
    }
    commands::logout(&mut s.context, now).unwrap();
    // The feature is checked before the permission, so the Treasurer is
    // told the feature is off.
    login(&mut s, "treasurer", now);
    assert_eq!(
        commands::create_fiscal_year(&mut s.context, year(2026), now)
            .unwrap_err()
            .kind,
        CommandErrorKind::FeatureUnavailable
    );
}

#[test]
fn a_license_without_funds_monitoring_blocks_the_fiscal_year_commands() {
    let mut s = setup(Entitlements::licensed([Feature::DashboardOverview]).with_all_switched_on());
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    assert_eq!(
        commands::list_fiscal_years(&mut s.context, now)
            .unwrap_err()
            .kind,
        CommandErrorKind::FeatureUnavailable
    );
}

#[test]
fn a_read_only_session_refuses_every_save_and_still_reads() {
    for (name, entitlements) in configurations() {
        for username in ["admin", "treasurer"] {
            let mut s = setup(entitlements.clone());
            db(&mut s)
                .connection()
                .execute(
                    "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
                    [],
                )
                .unwrap();
            let status = db(&mut s).verify_audit_chain().unwrap();
            assert!(!status.status().is_intact());
            let now = Moment::now();
            login(&mut s, username, now);
            assert!(
                commands::get_session(&mut s.context, now)
                    .unwrap()
                    .read_only
            );
            for (command, outcome) in every_command(&mut s, now) {
                let is_read = command.starts_with("get_") || command.starts_with("list_");
                match outcome {
                    None => assert!(is_read, "{name} {username} {command} saved"),
                    Some(CommandErrorKind::PermissionDenied) => {}
                    // No profile could be saved, so this one stops earlier
                    // with "save the barangay profile first".
                    Some(CommandErrorKind::Failed) if command == "save_signatories" => {}
                    Some(kind) => {
                        assert!(!is_read, "{name} {username} {command}: {kind:?}");
                        assert_eq!(kind, CommandErrorKind::ReadOnly, "{name} {command}");
                    }
                }
            }
            for table in ["fiscal_years", "accounting_periods", "barangay_profile"] {
                assert_eq!(
                    count(&mut s, &format!("SELECT count(*) FROM {table}")),
                    0,
                    "{name} {username} {table}"
                );
            }
            assert_eq!(
                count(
                    &mut s,
                    "SELECT count(*) FROM settings WHERE key <> 'audit.chain_head'"
                ),
                0,
                "{name} {username}"
            );
        }
    }
}

#[test]
fn the_administrator_saves_each_tab_and_the_session_follows() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);

    let empty = commands::get_settings(&mut s.context, now).unwrap();
    assert_eq!(empty.profile, None);
    assert_eq!(empty.rcd_numbering.pattern, "{YYYY}-{MM}-{SERIAL}");
    assert_eq!(empty.rcd_numbering.serial_digits, 4);
    assert_eq!(empty.rcd_numbering.preview, "2027-03-0045");
    assert_eq!(empty.text_size, "normal");

    // Signatories need the profile first; nothing is written.
    let before = audit_count(&mut s);
    let refused = commands::save_signatories(&mut s.context, signatories(), now).unwrap_err();
    assert_eq!(refused.kind, CommandErrorKind::Failed);
    assert!(refused.message.contains("barangay profile"), "{refused}");
    assert_eq!(audit_count(&mut s), before);

    let saved = commands::save_barangay_profile(&mut s.context, profile(), now).unwrap();
    assert_eq!(
        saved.profile.unwrap().barangay_name,
        "Barangay Synthetic".to_owned()
    );
    let saved = commands::save_signatories(&mut s.context, signatories(), now).unwrap();
    assert_eq!(saved.signatories.treasurer_name, "Teresa Sample");
    let saved = commands::save_numbering(&mut s.context, numbering(), now).unwrap();
    assert_eq!(saved.rcd_numbering.preview, "RCD-2027-00045");
    assert_eq!(saved.dv_numbering.preview, "2027-03-0045");
    let saved = commands::save_display(&mut s.context, display(), now).unwrap();
    assert_eq!(saved.text_size, "larger");
    let security = commands::save_security_settings(&mut s.context, security(), now).unwrap();
    assert_eq!(security.auto_lock_minutes, 15);
    assert_eq!(security.lockout_attempts, 5);

    let session = commands::get_session(&mut s.context, now).unwrap();
    assert_eq!(session.barangay_name.as_deref(), Some("Barangay Synthetic"));
    assert_eq!(session.text_size, "larger");
    // The new auto-lock time applies from the next sign-in.
    assert_eq!(session.auto_lock_minutes, 10);
    commands::logout(&mut s.context, now).unwrap();
    login(&mut s, "admin", now);
    let session = commands::get_session(&mut s.context, now).unwrap();
    assert_eq!(session.auto_lock_minutes, 15);
    db(&mut s).verify_audit_chain().unwrap();
}

#[test]
fn an_invalid_value_is_refused_with_a_plain_message_and_nothing_changes() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);
    let before = audit_count(&mut s);
    let mut bad = numbering();
    bad.dv_pattern = "DV-{SERIAL".into();
    let error = commands::save_numbering(&mut s.context, bad, now).unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    assert!(!error.message.is_empty());
    let error = commands::save_security_settings(
        &mut s.context,
        SaveSecuritySettingsRequest {
            auto_lock_minutes: "0".into(),
        },
        now,
    )
    .unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    let error = commands::save_display(
        &mut s.context,
        SaveDisplayRequest {
            text_size: "huge".into(),
        },
        now,
    )
    .unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    let mut blank = profile();
    blank.province = "  ".into();
    let error = commands::save_barangay_profile(&mut s.context, blank, now).unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    assert_eq!(audit_count(&mut s), before);
    let settings = commands::get_settings(&mut s.context, now).unwrap();
    assert_eq!(settings.dv_numbering.pattern, "{YYYY}-{MM}-{SERIAL}");
    assert_eq!(settings.text_size, "normal");
    assert_eq!(settings.profile, None);
}

#[test]
fn the_treasurer_creates_a_fiscal_year_once_with_twelve_open_periods() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    let empty = commands::list_fiscal_years(&mut s.context, now).unwrap();
    assert!(empty.years.is_empty());
    assert_eq!(empty.first_year, 2000);

    let before = audit_count(&mut s);
    let list = commands::create_fiscal_year(&mut s.context, year(2024), now).unwrap();
    assert_eq!(audit_count(&mut s), before + 1);
    let created = &list.years[0];
    assert_eq!(created.year, 2024);
    assert_eq!(created.start_date, "2024-01-01");
    assert_eq!(created.end_date, "2024-12-31");
    assert_eq!(created.status, "Open");
    assert_eq!(created.periods.len(), 12);
    assert_eq!(created.periods[1].label, "February 2024");
    assert_eq!(created.periods[1].end_date, "2024-02-29");
    assert!(created.periods.iter().all(|p| p.status == "Open"));

    let again = commands::create_fiscal_year(&mut s.context, year(2024), now).unwrap_err();
    assert_eq!(again.kind, CommandErrorKind::Failed);
    assert!(again.message.contains("2024 already exists"), "{again}");
    let too_early = commands::create_fiscal_year(&mut s.context, year(1999), now).unwrap_err();
    assert_eq!(too_early.kind, CommandErrorKind::Failed);
    let too_late =
        commands::create_fiscal_year(&mut s.context, year(empty.last_year + 1), now).unwrap_err();
    assert_eq!(too_late.kind, CommandErrorKind::Failed);
    assert_eq!(audit_count(&mut s), before + 1);
    assert_eq!(count(&mut s, "SELECT count(*) FROM fiscal_years"), 1);
    assert_eq!(count(&mut s, "SELECT count(*) FROM accounting_periods"), 12);
    db(&mut s).verify_audit_chain().unwrap();
}

#[test]
fn the_menu_shows_settings_to_the_administrator_and_fiscal_years_to_the_treasurer() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    for (username, has_settings, has_years) in [
        ("admin", true, false),
        ("treasurer", false, true),
        ("encoder", false, false),
        ("viewer", false, false),
    ] {
        login(&mut s, username, now);
        let menu: Vec<String> = commands::get_session(&mut s.context, now)
            .unwrap()
            .menu
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        assert_eq!(
            menu.contains(&"settings".to_owned()),
            has_settings,
            "{username}"
        );
        assert_eq!(
            menu.contains(&"fiscal-years".to_owned()),
            has_years,
            "{username}"
        );
        commands::logout(&mut s.context, now).unwrap();
    }
}

#[test]
fn reading_settings_or_fiscal_years_does_not_postpone_the_auto_lock() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let start = Moment::now();
    login(&mut s, "admin", start);
    let at = |minutes: u64| start.later(std::time::Duration::from_secs(minutes * 60));
    for minute in [3, 6, 9] {
        commands::get_settings(&mut s.context, at(minute)).unwrap();
        commands::get_security_settings(&mut s.context, at(minute)).unwrap();
    }
    assert_eq!(
        commands::get_settings(&mut s.context, at(11))
            .unwrap_err()
            .kind,
        CommandErrorKind::SessionEnded
    );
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
