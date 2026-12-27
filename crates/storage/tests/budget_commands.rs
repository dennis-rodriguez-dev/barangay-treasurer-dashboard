//! The budget commands (M5-02 to M5-06, decision 0020) through the command
//! guard, exactly as the Tauri shell calls them: session, then feature, then
//! permission, then the service. Synthetic data, temporary folders and an
//! in-memory key.
#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{
    Edition, Entitlements, Feature, Page, Permission, Role, format_iso_date, ph_date_of,
};
use treasurer_storage::commands::{
    self, BudgetIdRequest, BudgetRequest, CancelBudgetRequest, CommandContext, CommandError,
    CommandErrorKind, CreateFiscalYearRequest, LoginRequest, RemoveBudgetItemRequest, SaobRequest,
    SaveBudgetItemRequest, SaveBudgetOrdinanceRequest, Secret, SetContinuingRequest, table,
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

fn today(now: Moment) -> String {
    format_iso_date(ph_date_of(now.utc))
}

fn stored(s: &mut Setup) -> i64 {
    count(s, "SELECT count(*) FROM budget_entries")
}

/// The Treasurer's set-up steps: the current fiscal year, funds and accounts.
fn prepare(s: &mut Setup, now: Moment) {
    login(s, "treasurer", now);
    let year = today(now)[..4].parse().unwrap();
    commands::create_fiscal_year(&mut s.context, CreateFiscalYearRequest { year }, now).unwrap();
    commands::load_fund_template(&mut s.context, now).unwrap();
    commands::load_account_seed(&mut s.context, now).unwrap();
    commands::logout(&mut s.context, now).unwrap();
}

fn item(s: &mut Setup, id: i64, code: &str, class: &str, amount: &str) -> SaveBudgetItemRequest {
    SaveBudgetItemRequest {
        id,
        item_id: None,
        account_id: count(
            s,
            &format!("SELECT coalesce((SELECT id FROM accounts WHERE code = '{code}'), 0)"),
        ),
        fund_id: 1,
        expense_class: class.into(),
        amount: amount.into(),
        reduces: false,
    }
}

fn ordinance(id: i64, now: Moment) -> SaveBudgetOrdinanceRequest {
    SaveBudgetOrdinanceRequest {
        id,
        ordinance_number: "Ordinance No. 1".into(),
        ordinance_date: today(now),
        funding_source: String::new(),
    }
}

fn saob(fiscal_year_id: i64, month: u32) -> SaobRequest {
    SaobRequest {
        fiscal_year_id,
        month,
    }
}

/// Calls every budget command once and returns each one's error kind, or
/// `None` where it succeeded. After [`prepare`] they all succeed for the
/// Treasurer. Budget 1 is posted; a supplemental draft is started and
/// discarded; budget 1 is cancelled and copied to a draft, also discarded.
fn every_command(s: &mut Setup, now: Moment) -> Vec<(&'static str, Option<CommandErrorKind>)> {
    fn outcome<T>(result: Result<T, CommandError>) -> Option<CommandErrorKind> {
        result.err().map(|error| error.kind)
    }
    let supplies = item(s, 1, "5-02-030", "mooe", "1,234.50");
    let power = item(s, 1, "5-02-070", "mooe", "500.00");
    let c = &mut s.context;
    let year = || BudgetRequest { fiscal_year_id: 1 };
    let id = |id| BudgetIdRequest { id };
    vec![
        (
            "get_budget_form",
            outcome(commands::get_budget_form(c, now)),
        ),
        (
            "start_annual_budget",
            outcome(commands::start_annual_budget(c, year(), now)),
        ),
        (
            "save_budget_ordinance",
            outcome(commands::save_budget_ordinance(c, ordinance(1, now), now)),
        ),
        (
            "save_budget_item",
            outcome(commands::save_budget_item(c, supplies, now)),
        ),
        (
            "remove_budget_item",
            commands::save_budget_item(c, power, now)
                .map(|draft| draft.items[1].id)
                .or_else(|error| match error.kind {
                    CommandErrorKind::Failed => Err(error),
                    _ => Ok(2),
                })
                .and_then(|item_id| {
                    commands::remove_budget_item(c, RemoveBudgetItemRequest { id: 1, item_id }, now)
                })
                .err()
                .map(|error| error.kind),
        ),
        (
            "preview_budget",
            outcome(commands::preview_budget(c, id(1), now)),
        ),
        ("post_budget", outcome(commands::post_budget(c, id(1), now))),
        ("get_budget", outcome(commands::get_budget(c, year(), now))),
        ("get_saob", outcome(commands::get_saob(c, saob(1, 0), now))),
        (
            "set_budget_item_continuing",
            outcome(commands::set_budget_item_continuing(
                c,
                SetContinuingRequest {
                    id: 1,
                    continuing: true,
                },
                now,
            )),
        ),
        (
            "start_supplemental_budget",
            outcome(commands::start_supplemental_budget(c, year(), now)),
        ),
        (
            "discard_budget_draft",
            outcome(commands::discard_budget_draft(c, id(2), now)),
        ),
        (
            "cancel_budget",
            outcome(commands::cancel_budget(
                c,
                CancelBudgetRequest {
                    id: 1,
                    reason: "Wrong amount".into(),
                },
                now,
            )),
        ),
        (
            "copy_cancelled_budget",
            outcome(commands::copy_cancelled_budget(c, id(1), now)),
        ),
        (
            "discard_budget_draft",
            outcome(commands::discard_budget_draft(c, id(2), now)),
        ),
    ]
}

/// A posted budget of ₱1,734.50, made by the Treasurer.
fn posted_budget(s: &mut Setup, now: Moment) {
    prepare(s, now);
    login(s, "treasurer", now);
    let supplies = item(s, 1, "5-02-030", "mooe", "1,234.50");
    let computer = item(s, 1, "5-04-020", "co", "500.00");
    let c = &mut s.context;
    commands::start_annual_budget(c, BudgetRequest { fiscal_year_id: 1 }, now).unwrap();
    commands::save_budget_ordinance(c, ordinance(1, now), now).unwrap();
    commands::save_budget_item(c, supplies, now).unwrap();
    commands::save_budget_item(c, computer, now).unwrap();
    commands::post_budget(c, BudgetIdRequest { id: 1 }, now).unwrap();
    commands::logout(c, now).unwrap();
}

const READS: [&str; 3] = ["get_budget_form", "get_budget", "get_saob"];

#[test]
fn every_command_is_in_the_table_with_its_feature_and_permission() {
    use Permission::{BudgetManage, ReportsView};
    let specs = [
        (&table::GET_BUDGET_FORM, ReportsView, false),
        (&table::GET_BUDGET, ReportsView, false),
        (&table::GET_BUDGET_ENTRY, ReportsView, false),
        (&table::GET_SAOB, ReportsView, false),
        (&table::START_ANNUAL_BUDGET, BudgetManage, true),
        (&table::START_SUPPLEMENTAL_BUDGET, BudgetManage, true),
        (&table::SET_BUDGET_ITEM_CONTINUING, BudgetManage, true),
        (&table::COPY_CANCELLED_BUDGET, BudgetManage, true),
        (&table::SAVE_BUDGET_ORDINANCE, BudgetManage, true),
        (&table::SAVE_BUDGET_ITEM, BudgetManage, true),
        (&table::REMOVE_BUDGET_ITEM, BudgetManage, true),
        (&table::DISCARD_BUDGET_DRAFT, BudgetManage, true),
        (&table::PREVIEW_BUDGET, BudgetManage, false),
        (&table::POST_BUDGET, BudgetManage, true),
        (&table::CANCEL_BUDGET, BudgetManage, true),
    ];
    for (spec, permission, activity) in specs {
        assert!(table::COMMANDS.contains(spec), "{}", spec.name);
        assert_eq!(
            spec.access,
            commands::Access::Permitted {
                feature: Feature::BudgetMonitoring,
                permission
            },
            "{}",
            spec.name
        );
        assert_eq!(spec.counts_as_activity, activity, "{}", spec.name);
        assert!(!spec.allowed_before_password_change, "{}", spec.name);
    }
    let in_table = table::COMMANDS
        .iter()
        .filter(|spec| {
            matches!(
                spec.access,
                commands::Access::Permitted {
                    feature: Feature::BudgetMonitoring,
                    ..
                }
            )
        })
        .count();
    assert_eq!(in_table, specs.len());
}

#[test]
fn without_a_session_every_command_is_refused_and_nothing_is_written() {
    for (name, entitlements) in configurations() {
        let mut s = setup(entitlements);
        let now = Moment::now();
        prepare(&mut s, now);
        let before = audit_count(&mut s);
        for (command, outcome) in every_command(&mut s, now) {
            assert_eq!(
                outcome,
                Some(CommandErrorKind::NotSignedIn),
                "{name} {command}"
            );
        }
        let error =
            commands::get_budget_entry(&mut s.context, BudgetIdRequest { id: 1 }, now).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::NotSignedIn, "{name}");
        assert_eq!((audit_count(&mut s), stored(&mut s)), (before, 0), "{name}");
    }
}

#[test]
fn each_role_can_do_exactly_what_the_matrix_allows_with_the_ui_bypassed() {
    for (name, entitlements) in configurations() {
        for (username, role) in [
            ("admin", Role::Administrator),
            ("encoder", Role::Encoder),
            ("viewer", Role::Viewer),
            ("treasurer", Role::Treasurer),
        ] {
            let mut s = setup(entitlements.clone());
            let now = Moment::now();
            prepare(&mut s, now);
            login(&mut s, username, now);
            for (command, outcome) in every_command(&mut s, now) {
                let permission = if READS.contains(&command) {
                    Permission::ReportsView
                } else {
                    Permission::BudgetManage
                };
                let expected = if role.allows(permission) {
                    None
                } else {
                    Some(CommandErrorKind::PermissionDenied)
                };
                assert_eq!(outcome, expected, "{name} {role:?} {command}");
            }
            assert_eq!(stored(&mut s), i64::from(role == Role::Treasurer));
            assert!(
                db(&mut s)
                    .verify_audit_chain()
                    .unwrap()
                    .status()
                    .is_intact()
            );
        }
    }
}

#[test]
fn the_budget_is_in_both_menus() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    for username in ["treasurer", "admin"] {
        login(&mut s, username, now);
        let menu = commands::get_session(&mut s.context, now).unwrap().menu;
        assert!(
            menu.iter().any(|entry| entry.key == Page::Budget.key()),
            "{username}"
        );
        commands::logout(&mut s.context, now).unwrap();
    }
}

#[test]
fn a_license_without_budgets_blocks_every_command() {
    for entitlements in [
        Entitlements::platform_only(),
        Entitlements::licensed([Feature::FundsMonitoring, Feature::CashbookComputation])
            .with_all_switched_on(),
    ] {
        let mut s = setup(entitlements);
        let now = Moment::now();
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
    }
}

#[test]
fn a_read_only_session_reads_the_budget_and_saves_nothing() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    posted_budget(&mut s, now);
    db(&mut s)
        .connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    db(&mut s).verify_audit_chain().unwrap();
    login(&mut s, "treasurer", now);
    let c = &mut s.context;
    let year = || BudgetRequest { fiscal_year_id: 1 };
    let budget = commands::get_budget(c, year(), now).unwrap();
    assert_eq!(budget.totals.total, "₱1,734.50");
    let cancel = CancelBudgetRequest {
        id: 1,
        reason: "Wrong amount".into(),
    };
    let error = commands::cancel_budget(c, cancel, now).unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::ReadOnly);
    assert_eq!(
        count(
            &mut s,
            "SELECT count(*) FROM budget_entries WHERE status = 'posted'"
        ),
        1
    );
}

#[test]
fn the_form_says_what_to_set_up_first() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "admin", now);
    let form = commands::get_budget_form(&mut s.context, now).unwrap();
    assert!(form.not_ready.contains("The Treasurer adds a fiscal year"));
    commands::logout(&mut s.context, now).unwrap();
    login(&mut s, "treasurer", now);
    let c = &mut s.context;
    let year: i32 = today(now)[..4].parse().unwrap();
    let form = commands::get_budget_form(c, now).unwrap();
    assert!(form.not_ready.contains("Fiscal years page"));
    for year in [year, year + 1] {
        commands::create_fiscal_year(c, CreateFiscalYearRequest { year }, now).unwrap();
    }
    let form = commands::get_budget_form(c, now).unwrap();
    assert!(form.not_ready.contains("Funds page"));
    commands::load_fund_template(c, now).unwrap();
    let form = commands::get_budget_form(c, now).unwrap();
    assert!(form.not_ready.contains("Chart of accounts page"));
    commands::load_account_seed(c, now).unwrap();
    let form = commands::get_budget_form(c, now).unwrap();
    assert_eq!(form.not_ready, "");
    // The current year is shown first, though the next one exists too.
    let shown = form.years.iter().find(|y| y.id == form.year_id).unwrap();
    assert_eq!(shown.label, year.to_string());
    assert_eq!(form.default_fund_id, Some(1));
    assert_eq!(form.classes.len(), 4);
    assert!(form.accounts.iter().all(|a| a.label.starts_with("5-")));
}

#[test]
fn the_treasurer_posts_a_budget_and_the_administrator_only_reads_it() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    posted_budget(&mut s, now);
    let year = || BudgetRequest { fiscal_year_id: 1 };
    login(&mut s, "treasurer", now);
    let budget = commands::get_budget(&mut s.context, year(), now).unwrap();
    assert!(!budget.can_start);
    assert!(budget.entries[0].can_cancel && !budget.entries[0].can_edit);
    let classes: Vec<_> = budget
        .totals
        .classes
        .iter()
        .map(|class| class.amount.as_str())
        .collect();
    assert_eq!(classes, ["₱1,234.50", "₱500.00"]);
    // A cancelled budget is copied only while the year has no other.
    let c = &mut s.context;
    let id = || BudgetIdRequest { id: 1 };
    let cancel = CancelBudgetRequest {
        id: 1,
        reason: "Wrong amount".into(),
    };
    assert!(
        commands::cancel_budget(c, cancel, now)
            .unwrap()
            .entry
            .can_copy
    );
    let copy = commands::copy_cancelled_budget(c, id(), now).unwrap();
    assert!(copy.entry.can_edit && copy.entry.ordinance_number == "Ordinance No. 1");
    let first = commands::get_budget_entry(c, id(), now).unwrap();
    assert!(!first.entry.can_copy);
    let budget = commands::get_budget(c, year(), now).unwrap();
    assert!(budget.items.is_empty() && !budget.can_start);
    commands::post_budget(c, BudgetIdRequest { id: 2 }, now).unwrap();
    commands::logout(&mut s.context, now).unwrap();

    login(&mut s, "admin", now);
    let c = &mut s.context;
    let form = commands::get_budget_form(c, now).unwrap();
    assert!(form.not_ready.is_empty() && form.accounts.is_empty() && form.funds.is_empty());
    let budget = commands::get_budget(c, year(), now).unwrap();
    assert_eq!(budget.totals.total, "₱1,734.50");
    assert_eq!(budget.items.len(), 2);
    let entry = &budget.entries[0];
    assert!(!(budget.can_start || entry.can_edit || entry.can_cancel || entry.can_copy));
    let detail = commands::get_budget_entry(c, BudgetIdRequest { id: 1 }, now).unwrap();
    assert_eq!(detail.entry.total, detail.totals.total);
}

#[test]
fn the_treasurer_moves_savings_and_the_administrator_only_reads_them() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    posted_budget(&mut s, now);
    login(&mut s, "treasurer", now);
    let year = || BudgetRequest { fiscal_year_id: 1 };
    let taken = SaveBudgetItemRequest {
        reduces: true,
        ..item(&mut s, 2, "5-02-030", "mooe", "234.50")
    };
    let given = item(&mut s, 2, "5-04-020", "co", "234.50");
    let c = &mut s.context;
    let form = commands::get_budget_form(c, now).unwrap();
    assert_eq!(form.sources.len(), 4);
    assert!(
        commands::get_budget(c, year(), now)
            .unwrap()
            .can_start_supplemental
    );
    let draft = commands::start_supplemental_budget(c, year(), now).unwrap();
    assert!(draft.entry.supplemental && draft.entry.can_edit);
    let mut heading = ordinance(2, now);
    heading.funding_source = "gift".into();
    let error = commands::save_budget_ordinance(c, heading, now).unwrap_err();
    assert!(
        error.message.contains("source of funds"),
        "{}",
        error.message
    );
    let mut heading = ordinance(2, now);
    heading.funding_source = "savings".into();
    let saved = commands::save_budget_ordinance(c, heading, now).unwrap();
    assert_eq!(saved.entry.funding_label, "Savings");
    commands::save_budget_item(c, taken, now).unwrap();
    let error = commands::preview_budget(c, BudgetIdRequest { id: 2 }, now).unwrap_err();
    assert!(
        error.message.contains("add up to zero"),
        "{}",
        error.message
    );
    let draft = commands::save_budget_item(c, given, now).unwrap();
    assert!(draft.items[0].reduces && draft.items[0].amount == "-₱234.50");
    let totals = &draft.totals;
    assert_eq!(
        [&totals.added, &totals.reduced, &totals.total],
        ["₱234.50", "₱234.50", "₱0.00"]
    );
    commands::post_budget(c, BudgetIdRequest { id: 2 }, now).unwrap();
    let mark = SetContinuingRequest {
        id: 2,
        continuing: true,
    };
    commands::set_budget_item_continuing(c, mark, now).unwrap();
    let next = today(now)[..4].parse::<i32>().unwrap() + 1;
    commands::create_fiscal_year(c, CreateFiscalYearRequest { year: next }, now).unwrap();
    commands::logout(c, now).unwrap();

    login(&mut s, "admin", now);
    let c = &mut s.context;
    let budget = commands::get_budget(c, year(), now).unwrap();
    assert_eq!(budget.totals.total, "₱1,734.50", "moving adds nothing");
    let shown: Vec<_> = budget
        .items
        .iter()
        .map(|i| (i.amount.as_str(), i.continuing))
        .collect();
    assert_eq!(shown, [("₱1,000.00", false), ("₱734.50", true)]);
    assert_eq!((budget.entries.len(), budget.supplementals.len()), (1, 1));
    assert!(!(budget.can_mark || budget.can_start_supplemental));
    assert!(!budget.supplementals[0].can_cancel);
    let later = commands::get_budget(c, BudgetRequest { fiscal_year_id: 2 }, now).unwrap();
    assert_eq!(later.continuing_total, "₱734.50");
    assert_eq!(
        later.totals.total, "₱0.00",
        "not part of the year's own budget"
    );

    // Both roles read the same statement, in the current month at first.
    let saob_of = |c: &mut CommandContext, year, month| {
        let info = commands::get_saob(c, saob(year, month), now).unwrap();
        (info.month, info)
    };
    let this_month: u32 = today(now)[5..7].parse().unwrap();
    let (month, info) = saob_of(c, 1, 0);
    assert_eq!((month, info.months.len()), (this_month, 12));
    assert!(info.state.contains("has not ended yet"), "{}", info.state);
    let amounts = &info.total;
    assert_eq!(
        [&amounts.original, &amounts.supplemental, &amounts.total],
        ["₱1,734.50", "₱0.00", "₱1,734.50"]
    );
    assert_eq!(
        [&amounts.obligations, &amounts.balance],
        ["₱0.00", "₱1,734.50"]
    );
    let taken = &info.current.classes[0].items[0].amounts;
    assert_eq!(
        [&taken.supplemental, &taken.balance],
        ["-₱234.50", "₱1,000.00"]
    );
    assert!(
        info.obligations_note
            .contains("disbursement vouchers posted in this app")
    );
    assert!(info.layout_note.contains("Provisional"));
    let (month, later) = saob_of(c, 2, 0);
    assert_eq!((month, later.current.classes.len()), (1, 0));
    assert_eq!(later.continuing.total.balance, "₱734.50");
    let error = commands::get_saob(c, saob(1, 13), now).unwrap_err();
    assert_eq!(error.kind, CommandErrorKind::Failed);
    commands::logout(c, now).unwrap();
    login(&mut s, "treasurer", now);
    assert_eq!(saob_of(&mut s.context, 1, 0).1, info);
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
