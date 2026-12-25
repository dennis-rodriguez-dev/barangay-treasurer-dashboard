//! The bank account, opening balance and deposit commands (M3-01 to M3-04,
//! decision 0017) through the command guard, exactly as the Tauri shell
//! calls them: session, then feature, then permission, then the service.
//! Each rule runs with the default entitlements and with every feature on.
//! Synthetic data, temporary folders and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{
    Edition, Entitlements, Feature, Page, Permission, Role, format_iso_date, format_long_date,
    ph_date_of,
};
use treasurer_storage::commands::{
    self, CancelDepositRequest, CancelRcdRequest, CommandContext, CommandError, CommandErrorKind,
    CreateBankAccountRequest, CreateBookletRequest, CreateFiscalYearRequest, DepositIdRequest,
    DepositRequest, ListDepositsRequest, LoginRequest, OpeningAccountInfo, OpeningBalancesRequest,
    OpeningLineInfo, PostReceiptRequest, RcdIdRequest, RcdRequest, ReceiptLineRequest,
    ReceiptRequest, SaveBarangayProfileRequest, SaveSignatoriesRequest, Secret, SetActiveRequest,
    UpdateBankAccountRequest, table,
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

/// The Administrator's profile, then the Treasurer's set-up steps: fiscal
/// year, funds, accounts, and RCD 1 with ₱1,234.50 in cash.
fn prepare(s: &mut Setup, now: Moment) {
    login(s, "admin", now);
    let profile = SaveBarangayProfileRequest {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Synthetic Town".into(),
        province: "Synthetic Province".into(),
        region: "Synthetic Region".into(),
        address: String::new(),
        contact: String::new(),
    };
    commands::save_barangay_profile(&mut s.context, profile, now).unwrap();
    let names = SaveSignatoriesRequest {
        punong_barangay_name: String::new(),
        treasurer_name: "Tess Treasurer".into(),
    };
    commands::save_signatories(&mut s.context, names, now).unwrap();
    commands::logout(&mut s.context, now).unwrap();
    login(s, "treasurer", now);
    let year = today(now)[..4].parse().unwrap();
    commands::create_fiscal_year(&mut s.context, CreateFiscalYearRequest { year }, now).unwrap();
    commands::load_fund_template(&mut s.context, now).unwrap();
    commands::load_account_seed(&mut s.context, now).unwrap();
    reported_receipt(s, now);
    commands::logout(&mut s.context, now).unwrap();
}

/// Posts one cash receipt and the RCD that reports it.
fn reported_receipt(s: &mut Setup, now: Moment) {
    let c = &mut s.context;
    let booklet = CreateBookletRequest {
        series: String::new(),
        first: "0051".into(),
        last: "0100".into(),
        next: String::new(),
        received_on: today(now),
    };
    commands::create_or_booklet(c, booklet, now).unwrap();
    let account_id = commands::get_receipt_form(c, now).unwrap().accounts[0].id;
    let receipt = ReceiptRequest {
        booklet_id: 1,
        number: "51".into(),
        date: today(now),
        payor: "Synthetic Payor".into(),
        payment_mode: "cash".into(),
        check_bank: String::new(),
        check_number: String::new(),
        check_date: String::new(),
        lines: vec![ReceiptLineRequest {
            account_id,
            fund_id: 1,
            amount: "1,234.50".into(),
        }],
    };
    let post = PostReceiptRequest {
        receipt,
        allow_skipped: false,
    };
    commands::post_receipt(c, post, now).unwrap();
    commands::post_rcd(c, RcdRequest { to: today(now) }, now).unwrap();
}

fn bank_account() -> CreateBankAccountRequest {
    CreateBankAccountRequest {
        bank_name: "Synthetic Bank".into(),
        branch: String::new(),
        account_name: "Barangay Synthetic".into(),
        account_number: "00-1234-5".into(),
    }
}

/// This month as the start month, ₱1,000.00 on hand and ₱50,000.00 in bank.
fn opening(s: &mut Setup, now: Moment) -> OpeningBalancesRequest {
    let start = format!("{}-01", &today(now)[..7]);
    let sql = format!(
        "SELECT coalesce((SELECT id FROM accounting_periods WHERE start_date = '{start}'), 0)"
    );
    OpeningBalancesRequest {
        start_month_id: count(s, &sql),
        lines: vec![OpeningLineInfo {
            description: "Old collections".into(),
            form: "cash".into(),
            amount: "1,000.00".into(),
        }],
        accounts: vec![OpeningAccountInfo {
            id: 1,
            amount: "50,000.00".into(),
        }],
    }
}

fn deposit(now: Moment) -> DepositRequest {
    DepositRequest {
        date: today(now),
        bank_account_id: 1,
        reference: "DS-1".into(),
        items: vec!["rcd-1-cash".into(), "opening-1".into()],
    }
}

fn cancel(id: i64) -> CancelDepositRequest {
    CancelDepositRequest {
        id,
        reason: "Wrong account".into(),
    }
}

/// Calls every new command once and returns each one's error kind, or
/// `None` where it succeeded. On a prepared database they all succeed for
/// the Treasurer.
fn every_command(s: &mut Setup, now: Moment) -> Vec<(&'static str, Option<CommandErrorKind>)> {
    fn outcome<T>(result: Result<T, CommandError>) -> Option<CommandErrorKind> {
        result.err().map(|error| error.kind)
    }
    let (first, second) = (opening(s, now), opening(s, now));
    let c = &mut s.context;
    vec![
        (
            "create_bank_account",
            outcome(commands::create_bank_account(c, bank_account(), now)),
        ),
        (
            "update_bank_account",
            outcome(commands::update_bank_account(
                c,
                UpdateBankAccountRequest {
                    id: 1,
                    bank_name: "Synthetic Bank".into(),
                    branch: "Main".into(),
                    account_name: "Barangay Synthetic".into(),
                    account_number: "00-1234-5".into(),
                },
                now,
            )),
        ),
        (
            "set_bank_account_active",
            outcome(commands::set_bank_account_active(
                c,
                SetActiveRequest {
                    id: 1,
                    active: true,
                },
                now,
            )),
        ),
        (
            "list_bank_accounts",
            outcome(commands::list_bank_accounts(c, now)),
        ),
        (
            "get_opening_balances",
            outcome(commands::get_opening_balances(c, now)),
        ),
        (
            "preview_opening_balances",
            outcome(commands::preview_opening_balances(c, first, now)),
        ),
        (
            "save_opening_balances",
            outcome(commands::save_opening_balances(c, second, now)),
        ),
        (
            "get_deposit_form",
            outcome(commands::get_deposit_form(c, now)),
        ),
        (
            "preview_deposit",
            outcome(commands::preview_deposit(c, deposit(now), now)),
        ),
        (
            "post_deposit",
            outcome(commands::post_deposit(c, deposit(now), now)),
        ),
        (
            "get_deposit",
            outcome(commands::get_deposit(c, DepositIdRequest { id: 1 }, now)),
        ),
        (
            "list_deposits",
            outcome(commands::list_deposits(
                c,
                ListDepositsRequest { page: 1 },
                now,
            )),
        ),
        (
            "cancel_deposit",
            outcome(commands::cancel_deposit(c, cancel(1), now)),
        ),
    ]
}

fn stored(s: &mut Setup) -> i64 {
    count(
        s,
        "SELECT (SELECT count(*) FROM bank_accounts) + (SELECT count(*) FROM opening_balances) \
         + (SELECT count(*) FROM opening_cash_items) + (SELECT count(*) FROM deposits)",
    )
}

#[test]
fn every_command_is_in_the_table_with_its_feature_and_permission() {
    use Permission::{BankReconcile, DepositsPost, FiscalYearsManage, TransactionsCancel};
    for (spec, permission, activity) in [
        (&table::LIST_BANK_ACCOUNTS, BankReconcile, false),
        (&table::CREATE_BANK_ACCOUNT, BankReconcile, true),
        (&table::UPDATE_BANK_ACCOUNT, BankReconcile, true),
        (&table::SET_BANK_ACCOUNT_ACTIVE, BankReconcile, true),
        (&table::GET_OPENING_BALANCES, FiscalYearsManage, false),
        (&table::PREVIEW_OPENING_BALANCES, FiscalYearsManage, false),
        (&table::SAVE_OPENING_BALANCES, FiscalYearsManage, true),
        (&table::GET_DEPOSIT_FORM, DepositsPost, false),
        (&table::LIST_DEPOSITS, DepositsPost, false),
        (&table::PREVIEW_DEPOSIT, DepositsPost, false),
        (&table::GET_DEPOSIT, DepositsPost, false),
        (&table::POST_DEPOSIT, DepositsPost, true),
        (&table::CANCEL_DEPOSIT, TransactionsCancel, true),
    ] {
        assert!(table::COMMANDS.contains(spec), "{}", spec.name);
        assert_eq!(
            spec.access,
            commands::Access::Permitted {
                feature: Feature::CashbookComputation,
                permission
            },
            "{}",
            spec.name
        );
        assert_eq!(spec.counts_as_activity, activity, "{}", spec.name);
        assert!(!spec.allowed_before_password_change, "{}", spec.name);
    }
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
        assert_eq!((audit_count(&mut s), stored(&mut s)), (before, 0), "{name}");
    }
}

#[test]
fn each_role_can_do_exactly_what_the_matrix_allows_with_the_ui_bypassed() {
    for (name, entitlements) in configurations() {
        for (username, role) in [
            ("admin", Role::Administrator),
            ("viewer", Role::Viewer),
            ("encoder", Role::Encoder),
            ("treasurer", Role::Treasurer),
        ] {
            let mut s = setup(entitlements.clone());
            let now = Moment::now();
            prepare(&mut s, now);
            login(&mut s, username, now);
            for (command, outcome) in every_command(&mut s, now) {
                let spec = table::COMMANDS
                    .iter()
                    .find(|spec| spec.name == command)
                    .unwrap();
                let commands::Access::Permitted { permission, .. } = spec.access else {
                    panic!("{command} has no permission");
                };
                if !role.allows(permission) {
                    assert_eq!(
                        outcome,
                        Some(CommandErrorKind::PermissionDenied),
                        "{name} {role:?} {command}"
                    );
                } else if role == Role::Treasurer {
                    assert_eq!(outcome, None, "{name} {command}");
                } else {
                    // The Encoder has no bank account to deposit into.
                    assert_ne!(
                        outcome,
                        Some(CommandErrorKind::PermissionDenied),
                        "{name} {role:?} {command}"
                    );
                }
            }
            if role != Role::Treasurer {
                assert_eq!(stored(&mut s), 0, "{name} {role:?}");
            }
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
fn the_page_is_in_the_treasurers_menu_only() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    for (username, expected) in [("treasurer", true), ("admin", false)] {
        login(&mut s, username, now);
        let menu = commands::get_session(&mut s.context, now).unwrap().menu;
        assert_eq!(
            menu.iter().any(|entry| entry.key == Page::Deposits.key()),
            expected,
            "{username}"
        );
        commands::logout(&mut s.context, now).unwrap();
    }
}

#[test]
fn a_license_without_the_cashbook_blocks_every_command() {
    for entitlements in [
        Entitlements::platform_only(),
        Entitlements::licensed([Feature::FundsMonitoring, Feature::CollectionsReceipts])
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
        assert_eq!(stored(&mut s), 0);
    }
}

#[test]
fn a_read_only_session_reads_and_saves_nothing() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    prepare(&mut s, now);
    login(&mut s, "treasurer", now);
    commands::create_bank_account(&mut s.context, bank_account(), now).unwrap();
    let request = opening(&mut s, now);
    commands::save_opening_balances(&mut s.context, request, now).unwrap();
    let mut post = deposit(now);
    post.items.pop();
    commands::post_deposit(&mut s.context, post, now).unwrap();
    commands::logout(&mut s.context, now).unwrap();
    db(&mut s)
        .connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    db(&mut s).verify_audit_chain().unwrap();
    login(&mut s, "treasurer", now);

    let before = stored(&mut s);
    let mut rest = deposit(now);
    rest.items.remove(0);
    let other = CreateBankAccountRequest {
        account_number: "77".into(),
        ..bank_account()
    };
    let mut changed = opening(&mut s, now);
    changed.lines.clear();
    let c = &mut s.context;
    commands::list_bank_accounts(c, now).unwrap();
    commands::get_opening_balances(c, now).unwrap();
    commands::get_deposit_form(c, now).unwrap();
    commands::list_deposits(c, ListDepositsRequest { page: 1 }, now).unwrap();
    commands::get_deposit(c, DepositIdRequest { id: 1 }, now).unwrap();
    let off = SetActiveRequest {
        id: 1,
        active: false,
    };
    for kind in [
        commands::create_bank_account(c, other, now)
            .unwrap_err()
            .kind,
        commands::set_bank_account_active(c, off, now)
            .unwrap_err()
            .kind,
        commands::save_opening_balances(c, changed, now)
            .unwrap_err()
            .kind,
        commands::post_deposit(c, rest, now).unwrap_err().kind,
        commands::cancel_deposit(c, cancel(1), now)
            .unwrap_err()
            .kind,
    ] {
        assert_eq!(kind, CommandErrorKind::ReadOnly);
    }
    assert_eq!(stored(&mut s), before);
}

#[test]
fn the_treasurer_goes_from_nothing_to_a_deposited_rcd() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    let form = commands::get_opening_balances(&mut s.context, now).unwrap();
    assert!(form.not_ready.contains("fiscal year"));
    commands::logout(&mut s.context, now).unwrap();
    prepare(&mut s, now);
    login(&mut s, "treasurer", now);
    let not_ready = |s: &mut Setup| {
        commands::get_deposit_form(&mut s.context, now)
            .unwrap()
            .not_ready
    };
    assert!(not_ready(&mut s).contains("bank account"));
    commands::create_bank_account(&mut s.context, bank_account(), now).unwrap();
    assert!(not_ready(&mut s).contains("opening balances"));

    let (request, again) = (opening(&mut s, now), opening(&mut s, now));
    let c = &mut s.context;
    let preview = commands::preview_opening_balances(c, request, now).unwrap();
    assert_eq!(
        (preview.cash.as_str(), preview.check.as_str()),
        ("₱1,000.00", "₱0.00")
    );
    assert_eq!(preview.accounts[0].label, "Synthetic Bank 00-1234-5");
    assert_eq!(preview.accounts[0].amount, "₱50,000.00");
    let saved = commands::save_opening_balances(c, again, now).unwrap();
    // The form gets back exactly what a correction can send again.
    assert!(saved.saved && saved.locked.is_empty());
    assert_eq!(saved.start_month, preview.start_month);
    assert_eq!(saved.lines[0].amount, "1,000.00");
    assert_eq!(saved.accounts[0].amount, "50,000.00");
    assert!(saved.months.iter().any(|m| m.id == saved.start_month_id));

    let form = commands::get_deposit_form(c, now).unwrap();
    assert_eq!(form.not_ready, "");
    assert_eq!(form.accounts[0].label, "Synthetic Bank 00-1234-5");
    let keys: Vec<&str> = form.items.iter().map(|item| item.key.as_str()).collect();
    assert_eq!(keys, ["opening-1", "rcd-1-cash"]);
    assert!(form.items[1].description.starts_with("RCD "));
    let preview = commands::preview_deposit(c, deposit(now), now).unwrap();
    assert_eq!(preview.total, "₱2,234.50");
    let bad = DepositRequest {
        items: vec!["rcd-1".into()],
        ..deposit(now)
    };
    commands::preview_deposit(c, bad, now).unwrap_err();
    let posted = commands::post_deposit(c, deposit(now), now).unwrap();
    assert_eq!(posted.items, preview.items);
    assert_eq!(
        (
            posted.deposit.total.as_str(),
            posted.deposit.status.as_str()
        ),
        ("₱2,234.50", "Posted")
    );
    assert!(
        !commands::get_opening_balances(c, now)
            .unwrap()
            .locked
            .is_empty()
    );

    // The RCD shows its own part of the deposit, and is locked.
    let rcd = commands::get_rcd(c, RcdIdRequest { id: 1 }, now).unwrap();
    assert_eq!(rcd.deposits.len(), 1);
    assert_eq!(rcd.deposits[0].amount, "₱1,234.50");
    assert_eq!(rcd.deposits[0].reference, "DS-1");
    assert!(!rcd.rcd.can_cancel);
    // A copy printed later has its own date, and the rest is as posted.
    assert_eq!(rcd.printed_on, format_long_date(ph_date_of(now.utc)));
    let later = Moment {
        utc: now.utc + chrono::Duration::days(1),
        ..now
    };
    let reprint = commands::get_rcd(c, RcdIdRequest { id: 1 }, later).unwrap();
    assert_eq!(reprint.printed_on, format_long_date(ph_date_of(later.utc)));
    assert_ne!(reprint.printed_on, rcd.printed_on);
    assert_eq!(reprint.report, rcd.report);
    let error = commands::cancel_rcd(
        c,
        CancelRcdRequest {
            id: 1,
            reason: "x".into(),
        },
        now,
    )
    .unwrap_err();
    assert!(error.message.contains("Cancel its deposit first"));

    commands::cancel_deposit(c, cancel(posted.deposit.id), now).unwrap();
    let cancelled = commands::get_deposit(c, DepositIdRequest { id: 1 }, now).unwrap();
    assert_eq!(cancelled.deposit.status, "Cancelled");
    assert_eq!(cancelled.items, posted.items);
    let rcd = commands::get_rcd(c, RcdIdRequest { id: 1 }, now).unwrap();
    assert!(rcd.deposits.is_empty() && rcd.rcd.can_cancel);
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
