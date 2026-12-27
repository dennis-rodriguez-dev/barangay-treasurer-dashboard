//! The funds and chart of accounts commands (M1-11, M1-12, decision 0013)
//! through the command guard, exactly as the Tauri shell calls them:
//! session, then feature, then permission, then the service. Each rule runs
//! with the default entitlements and with every feature on. Synthetic data,
//! temporary folders and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{Edition, Entitlements, Feature, Role};
use treasurer_storage::commands::{
    self, CommandContext, CommandError, CommandErrorKind, CreateAccountRequest, CreateFundRequest,
    ListAccountsRequest, LoginRequest, Secret, SetActiveRequest, UpdateAccountRequest,
    UpdateFundRequest, table,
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

fn new_fund(code: &str) -> CreateFundRequest {
    CreateFundRequest {
        code: code.into(),
        name: "Synthetic Fund".into(),
        set_aside: "10".into(),
    }
}

fn new_account(code: &str) -> CreateAccountRequest {
    CreateAccountRequest {
        code: code.into(),
        title: "Synthetic Fees".into(),
        account_class: "income".into(),
    }
}

fn search(query: &str) -> ListAccountsRequest {
    ListAccountsRequest {
        query: query.into(),
    }
}

/// Calls every new command once and returns each one's error kind, or
/// `None` where it succeeded. Ids refer to rows that may not exist; a
/// refusal by the guard comes before the service looks.
fn every_command(s: &mut Setup, now: Moment) -> Vec<(&'static str, Option<CommandErrorKind>)> {
    fn outcome<T>(result: Result<T, CommandError>) -> Option<CommandErrorKind> {
        result.err().map(|error| error.kind)
    }
    let c = &mut s.context;
    vec![
        ("list_funds", outcome(commands::list_funds(c, now))),
        (
            "load_fund_template",
            outcome(commands::load_fund_template(c, now)),
        ),
        (
            "create_fund",
            outcome(commands::create_fund(c, new_fund("TF"), now)),
        ),
        (
            "update_fund",
            outcome(commands::update_fund(
                c,
                UpdateFundRequest {
                    id: 1,
                    code: "GF".into(),
                    name: "General Fund".into(),
                    set_aside: "0".into(),
                },
                now,
            )),
        ),
        (
            "set_fund_active",
            outcome(commands::set_fund_active(
                c,
                SetActiveRequest {
                    id: 1,
                    active: true,
                },
                now,
            )),
        ),
        (
            "list_accounts",
            outcome(commands::list_accounts(c, search(""), now)),
        ),
        (
            "load_account_seed",
            outcome(commands::load_account_seed(c, now)),
        ),
        (
            "create_account",
            outcome(commands::create_account(c, new_account("9-01"), now)),
        ),
        (
            "update_account",
            outcome(commands::update_account(
                c,
                UpdateAccountRequest {
                    id: 1,
                    code: "4-01-010".into(),
                    title: "Share from Real Property Tax".into(),
                    account_class: "income".into(),
                },
                now,
            )),
        ),
        (
            "set_account_active",
            outcome(commands::set_account_active(
                c,
                SetActiveRequest {
                    id: 1,
                    active: true,
                },
                now,
            )),
        ),
    ]
}

#[test]
fn every_new_command_is_in_the_table_under_funds_monitoring_for_the_treasurer() {
    for spec in [
        &table::LIST_FUNDS,
        &table::CREATE_FUND,
        &table::UPDATE_FUND,
        &table::SET_FUND_ACTIVE,
        &table::LOAD_FUND_TEMPLATE,
        &table::LIST_ACCOUNTS,
        &table::CREATE_ACCOUNT,
        &table::UPDATE_ACCOUNT,
        &table::SET_ACCOUNT_ACTIVE,
        &table::LOAD_ACCOUNT_SEED,
    ] {
        assert!(table::COMMANDS.contains(spec), "{}", spec.name);
        match spec.access {
            commands::Access::Permitted {
                feature,
                permission,
            } => {
                assert_eq!(feature, Feature::FundsMonitoring, "{}", spec.name);
                let expected = if spec.name.contains("account") {
                    treasurer_core::Permission::AccountsManage
                } else {
                    treasurer_core::Permission::FundsManage
                };
                assert_eq!(permission, expected, "{}", spec.name);
            }
            other => panic!("{} is {other:?}", spec.name),
        }
        // Reads are not activity; changes are.
        assert_eq!(
            spec.counts_as_activity,
            !spec.name.starts_with("list_"),
            "{}",
            spec.name
        );
    }
    // Nothing deletes a fund or an account. The one command that removes
    // anything takes an item out of a budget draft (decision 0020).
    assert!(
        table::COMMANDS
            .iter()
            .filter(|spec| spec.name != table::REMOVE_BUDGET_ITEM.name)
            .all(|spec| !spec.name.starts_with("delete_") && !spec.name.contains("remove"))
    );
}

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
        assert_eq!(count(&mut s, "SELECT count(*) FROM funds"), 0, "{name}");
        assert_eq!(count(&mut s, "SELECT count(*) FROM accounts"), 0, "{name}");
    }
}

#[test]
fn only_the_treasurer_manages_funds_and_accounts_even_with_the_ui_bypassed() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        for (username, role) in [
            ("admin", Role::Administrator),
            ("encoder", Role::Encoder),
            ("viewer", Role::Viewer),
            ("treasurer", Role::Treasurer),
        ] {
            let now = Moment::now();
            login(&mut s, username, now);
            let before = count(&mut s, "SELECT count(*) FROM funds")
                + count(&mut s, "SELECT count(*) FROM accounts");
            for (command, outcome) in every_command(&mut s, now) {
                let expected =
                    (role != Role::Treasurer).then_some(CommandErrorKind::PermissionDenied);
                assert_eq!(outcome, expected, "{name} {role:?} {command}");
            }
            if role != Role::Treasurer {
                let after = count(&mut s, "SELECT count(*) FROM funds")
                    + count(&mut s, "SELECT count(*) FROM accounts");
                assert_eq!(after, before);
            }
            commands::logout(&mut s.context, now).unwrap();
        }
        // The Treasurer loaded the template and the list, and added one of
        // each.
        assert_eq!(count(&mut s, "SELECT count(*) FROM funds"), 8, "{name}");
        let seeded =
            i64::try_from(treasurer_core::accounts::seed_accounts().unwrap().len()).unwrap();
        assert_eq!(
            count(&mut s, "SELECT count(*) FROM accounts"),
            seeded + 1,
            "{name}"
        );
        db(&mut s).verify_audit_chain().unwrap();
    }
}

#[test]
fn a_license_without_funds_monitoring_blocks_every_new_command() {
    for entitlements in [
        Entitlements::platform_only(),
        Entitlements::licensed([Feature::DashboardOverview]).with_all_switched_on(),
    ] {
        let mut s = setup(entitlements);
        let now = Moment::now();
        // The feature is checked before the permission, so both roles are
        // told the feature is off.
        for username in ["treasurer", "admin"] {
            login(&mut s, username, now);
            for (command, outcome) in every_command(&mut s, now) {
                assert_eq!(
                    outcome,
                    Some(CommandErrorKind::FeatureUnavailable),
                    "{username} {command}"
                );
            }
            commands::logout(&mut s.context, now).unwrap();
        }
        assert_eq!(count(&mut s, "SELECT count(*) FROM funds"), 0);
        assert_eq!(count(&mut s, "SELECT count(*) FROM accounts"), 0);
    }
}

#[test]
fn a_read_only_session_refuses_every_change_and_still_reads() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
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
        for (command, outcome) in every_command(&mut s, now) {
            if command.starts_with("list_") {
                assert_eq!(outcome, None, "{name} {command}");
            } else if command.starts_with("update_") || command.starts_with("set_") {
                // No fund exists, so these stop at "not found" or the
                // read-only refusal; either way nothing is written.
                assert!(
                    matches!(
                        outcome,
                        Some(CommandErrorKind::ReadOnly | CommandErrorKind::Failed)
                    ),
                    "{name} {command}: {outcome:?}"
                );
            } else {
                assert_eq!(
                    outcome,
                    Some(CommandErrorKind::ReadOnly),
                    "{name} {command}"
                );
            }
        }
        assert_eq!(count(&mut s, "SELECT count(*) FROM funds"), 0, "{name}");
        assert_eq!(count(&mut s, "SELECT count(*) FROM accounts"), 0, "{name}");
    }
}

#[test]
fn the_treasurer_loads_the_template_and_sees_formatted_funds() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    let empty = commands::list_funds(&mut s.context, now).unwrap();
    assert!(empty.funds.is_empty());
    assert_eq!(empty.template_missing, 7);

    let loaded = commands::load_fund_template(&mut s.context, now).unwrap();
    assert_eq!(loaded.added, 7);
    assert_eq!(loaded.funds.template_missing, 0);
    let df = &loaded.funds.funds[1];
    assert_eq!(df.code, "DF");
    assert_eq!(df.set_aside, "20.00%");
    assert_eq!(df.set_aside_input, "20.00");
    assert_eq!(df.calculation_base, "Annual NTA");
    assert!(df.legal_reference.starts_with("LGC s. 287"));
    assert_eq!(df.status, "Active");
    assert!(df.active && !df.used);
    let gf = &loaded.funds.funds[0];
    assert_eq!(
        (gf.set_aside.as_str(), gf.calculation_base.as_str()),
        ("0.00%", "")
    );
    assert_eq!(
        commands::load_fund_template(&mut s.context, now)
            .unwrap()
            .added,
        0
    );

    // A fund the user adds has no base or reference text.
    let added = commands::create_fund(&mut s.context, new_fund("tf"), now).unwrap();
    let tf = added.funds.iter().find(|f| f.code == "TF").unwrap();
    assert_eq!(
        (tf.set_aside.as_str(), tf.legal_reference.as_str()),
        ("10.00%", "")
    );

    let off = commands::set_fund_active(
        &mut s.context,
        SetActiveRequest {
            id: tf.id,
            active: false,
        },
        now,
    )
    .unwrap();
    let tf = off.funds.iter().find(|f| f.code == "TF").unwrap();
    assert_eq!((tf.active, tf.status.as_str()), (false, "Inactive"));

    let error = commands::create_fund(&mut s.context, new_fund("GF"), now).unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    assert_eq!(
        error.message,
        "The fund code GF is already used. Nothing was changed."
    );
    db(&mut s).verify_audit_chain().unwrap();
}

#[test]
fn the_treasurer_loads_the_account_list_and_searches_it() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    let empty = commands::list_accounts(&mut s.context, search(""), now).unwrap();
    let seeded = u32::try_from(treasurer_core::accounts::seed_accounts().unwrap().len()).unwrap();
    assert_eq!((empty.total, empty.seed_missing), (0, seeded));
    let classes: Vec<&str> = empty.classes.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(classes, ["income", "expense"]);

    let loaded = commands::load_account_seed(&mut s.context, now).unwrap();
    assert_eq!(loaded.added, seeded);
    let found = commands::list_accounts(&mut s.context, search("ELECTRICITY"), now).unwrap();
    assert_eq!(found.total, seeded);
    assert_eq!(found.seed_missing, 0);
    assert_eq!(found.accounts.len(), 1);
    let electricity = &found.accounts[0];
    assert_eq!(electricity.code, "5-02-070");
    assert_eq!(
        (
            electricity.class_label.as_str(),
            electricity.status.as_str()
        ),
        ("Expense", "Active")
    );
    assert!(!electricity.used);

    commands::update_account(
        &mut s.context,
        UpdateAccountRequest {
            id: electricity.id,
            code: electricity.code.clone(),
            title: "Electricity".into(),
            account_class: "expense".into(),
        },
        now,
    )
    .unwrap();
    commands::set_account_active(
        &mut s.context,
        SetActiveRequest {
            id: electricity.id,
            active: false,
        },
        now,
    )
    .unwrap();
    let after = commands::list_accounts(&mut s.context, search("5-02-070"), now).unwrap();
    assert_eq!(after.accounts[0].title, "Electricity");
    assert_eq!(after.accounts[0].status, "Inactive");

    let error = commands::create_account(&mut s.context, new_account("5-02-070"), now).unwrap_err();
    assert_eq!(
        error.message,
        "The account code 5-02-070 is already used. Nothing was changed."
    );
    let error = commands::create_account(
        &mut s.context,
        CreateAccountRequest {
            code: "1-01".into(),
            title: "Cash".into(),
            account_class: "asset".into(),
        },
        now,
    )
    .unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    assert!(error.message.starts_with("The account class is not valid"));
    db(&mut s).verify_audit_chain().unwrap();
}

#[test]
fn the_menu_shows_funds_and_accounts_to_the_treasurer_only() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    for (username, expected) in [
        ("admin", false),
        ("treasurer", true),
        ("encoder", false),
        ("viewer", false),
    ] {
        login(&mut s, username, now);
        let menu: Vec<String> = commands::get_session(&mut s.context, now)
            .unwrap()
            .menu
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        assert_eq!(menu.contains(&"funds".to_owned()), expected, "{username}");
        assert_eq!(
            menu.contains(&"chart-of-accounts".to_owned()),
            expected,
            "{username}"
        );
        commands::logout(&mut s.context, now).unwrap();
    }
}

#[test]
fn reading_funds_or_accounts_does_not_postpone_the_auto_lock() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let start = Moment::now();
    login(&mut s, "treasurer", start);
    let at = |minutes: u64| start.later(std::time::Duration::from_secs(minutes * 60));
    for minute in [3, 6, 9] {
        commands::list_funds(&mut s.context, at(minute)).unwrap();
        commands::list_accounts(&mut s.context, search("fees"), at(minute)).unwrap();
    }
    assert_eq!(
        commands::list_funds(&mut s.context, at(11))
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
