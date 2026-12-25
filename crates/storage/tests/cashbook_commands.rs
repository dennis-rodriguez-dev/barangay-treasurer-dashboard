//! The bank credit and cashbook commands (M3-05 and M3-06, decision 0017)
//! through the command guard, exactly as the Tauri shell calls them:
//! session, then feature, then permission, then the service. Synthetic
//! data, temporary folders and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{
    Edition, Entitlements, Feature, Page, Permission, Role, format_iso_date, ph_date_of,
};
use treasurer_storage::commands::{
    self, BankCreditIdRequest, BankCreditRequest, CancelBankCreditRequest, CancelDepositRequest,
    CancelRcdRequest, CashbookRequest, CommandContext, CommandError, CommandErrorKind,
    CreateBankAccountRequest, CreateBookletRequest, CreateFiscalYearRequest, DepositRequest,
    ListBankCreditsRequest, LoginRequest, OpeningAccountInfo, OpeningBalancesRequest,
    OpeningLineInfo, PostReceiptRequest, RcdRequest, ReceiptLineRequest, ReceiptRequest,
    SaveBarangayProfileRequest, SaveSignatoriesRequest, Secret, table,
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

/// Adds the bank account, the opening balances and a deposit of RCD 1 to a
/// [`prepare`]d database.
fn start_books(s: &mut Setup, now: Moment) {
    login(s, "treasurer", now);
    commands::create_bank_account(&mut s.context, bank_account(), now).unwrap();
    let request = opening(s, now);
    commands::save_opening_balances(&mut s.context, request, now).unwrap();
    commands::post_deposit(&mut s.context, deposit(now), now).unwrap();
    commands::logout(&mut s.context, now).unwrap();
}

fn credit(now: Moment, reference: &str) -> BankCreditRequest {
    BankCreditRequest {
        date: today(now),
        bank_account_id: 1,
        reference: reference.into(),
        source: "National Tax Allotment".into(),
        lines: vec![ReceiptLineRequest {
            account_id: 1,
            fund_id: 1,
            amount: "100,000.00".into(),
        }],
    }
}

fn cancel(id: i64) -> CancelBankCreditRequest {
    CancelBankCreditRequest {
        id,
        reason: "Wrong amount".into(),
    }
}

fn this_month(s: &mut Setup, now: Moment) -> i64 {
    let day = today(now);
    count(
        s,
        &format!(
            "SELECT coalesce((SELECT id FROM accounting_periods \
             WHERE '{day}' BETWEEN start_date AND end_date), 0)"
        ),
    )
}

/// Calls every new command once and returns each one's error kind, or
/// `None` where it succeeded. After [`start_books`] they all succeed for the
/// Treasurer.
fn every_command(s: &mut Setup, now: Moment) -> Vec<(&'static str, Option<CommandErrorKind>)> {
    fn outcome<T>(result: Result<T, CommandError>) -> Option<CommandErrorKind> {
        result.err().map(|error| error.kind)
    }
    let month_id = this_month(s, now);
    let c = &mut s.context;
    let page = ListBankCreditsRequest { page: 1 };
    let book = CashbookRequest {
        month_id,
        bank_account_id: Some(1),
    };
    vec![
        (
            "get_bank_credit_form",
            outcome(commands::get_bank_credit_form(c, now)),
        ),
        (
            "preview_bank_credit",
            outcome(commands::preview_bank_credit(c, credit(now, "CM-1"), now)),
        ),
        (
            "post_bank_credit",
            outcome(commands::post_bank_credit(c, credit(now, "CM-1"), now)),
        ),
        (
            "get_bank_credit",
            outcome(commands::get_bank_credit(
                c,
                BankCreditIdRequest { id: 1 },
                now,
            )),
        ),
        (
            "list_bank_credits",
            outcome(commands::list_bank_credits(c, page, now)),
        ),
        (
            "cancel_bank_credit",
            outcome(commands::cancel_bank_credit(c, cancel(1), now)),
        ),
        (
            "get_cashbook_form",
            outcome(commands::get_cashbook_form(c, now)),
        ),
        (
            "get_cashbook",
            outcome(commands::get_cashbook(c, book, now)),
        ),
    ]
}

fn stored(s: &mut Setup) -> i64 {
    count(s, "SELECT count(*) FROM bank_credits")
}

#[test]
fn every_command_is_in_the_table_with_its_feature_and_permission() {
    use Permission::{DepositsPost, ReportsView, TransactionsCancel};
    for (spec, permission, activity) in [
        (&table::GET_BANK_CREDIT_FORM, DepositsPost, false),
        (&table::LIST_BANK_CREDITS, DepositsPost, false),
        (&table::PREVIEW_BANK_CREDIT, DepositsPost, false),
        (&table::GET_BANK_CREDIT, DepositsPost, false),
        (&table::POST_BANK_CREDIT, DepositsPost, true),
        (&table::CANCEL_BANK_CREDIT, TransactionsCancel, true),
        (&table::GET_CASHBOOK_FORM, ReportsView, false),
        (&table::GET_CASHBOOK, ReportsView, false),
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
        start_books(&mut s, now);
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
            ("treasurer", Role::Treasurer),
        ] {
            let mut s = setup(entitlements.clone());
            let now = Moment::now();
            prepare(&mut s, now);
            start_books(&mut s, now);
            login(&mut s, username, now);
            for (command, outcome) in every_command(&mut s, now) {
                // The Administrator reads the cashbooks and posts nothing.
                let expected = if role == Role::Treasurer || command.contains("cashbook") {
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
fn the_cashbook_is_in_both_menus() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    for username in ["treasurer", "admin"] {
        login(&mut s, username, now);
        let menu = commands::get_session(&mut s.context, now).unwrap().menu;
        assert!(
            menu.iter().any(|entry| entry.key == Page::Cashbook.key()),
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
    }
}

#[test]
fn a_read_only_session_reads_the_books_and_saves_nothing() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    prepare(&mut s, now);
    start_books(&mut s, now);
    login(&mut s, "treasurer", now);
    commands::post_bank_credit(&mut s.context, credit(now, "CM-1"), now).unwrap();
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
    let month_id = this_month(&mut s, now);
    let c = &mut s.context;
    let book = CashbookRequest {
        month_id,
        bank_account_id: None,
    };
    commands::get_cashbook(c, book, now).unwrap();
    for kind in [
        commands::post_bank_credit(c, credit(now, "CM-2"), now)
            .unwrap_err()
            .kind,
        commands::cancel_bank_credit(c, cancel(1), now)
            .unwrap_err()
            .kind,
    ] {
        assert_eq!(kind, CommandErrorKind::ReadOnly);
    }
    assert_eq!(
        count(
            &mut s,
            "SELECT count(*) FROM bank_credits WHERE status = 'posted'"
        ),
        1
    );
}

#[test]
fn the_treasurer_goes_from_a_credit_to_both_books() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    prepare(&mut s, now);
    login(&mut s, "treasurer", now);
    let c = &mut s.context;
    let form = commands::get_bank_credit_form(c, now).unwrap();
    assert!(form.not_ready.contains("bank account"));
    commands::create_bank_account(c, bank_account(), now).unwrap();
    let form = commands::get_bank_credit_form(c, now).unwrap();
    assert!(form.not_ready.contains("opening balances"));
    let books = commands::get_cashbook_form(c, now).unwrap();
    assert!(books.not_ready.contains("opening balances") && books.months.is_empty());
    let request = opening(&mut s, now);
    let c = &mut s.context;
    commands::save_opening_balances(c, request, now).unwrap();
    commands::post_deposit(c, deposit(now), now).unwrap();

    let form = commands::get_bank_credit_form(c, now).unwrap();
    assert_eq!(form.not_ready, "");
    assert_eq!(form.default_fund_id, Some(1));
    assert_eq!(form.bank_accounts[0].label, "Synthetic Bank 00-1234-5");
    assert!(!form.accounts.is_empty() && form.max_lines == 10);
    let preview = commands::preview_bank_credit(c, credit(now, "CM-1"), now).unwrap();
    assert_eq!(preview.total, "₱100,000.00");
    let posted = commands::post_bank_credit(c, credit(now, "CM-1"), now).unwrap();
    assert_eq!(posted.lines, preview.lines);
    assert!(posted.credit.can_cancel && posted.credit.status == "Posted");

    let books = commands::get_cashbook_form(c, now).unwrap();
    assert_eq!((books.not_ready.as_str(), books.months.len()), ("", 1));
    let month_id = books.months[0].id;
    let mut read = |bank_account_id| {
        let request = CashbookRequest {
            month_id,
            bank_account_id,
        };
        commands::get_cashbook(c, request, now).unwrap()
    };
    let treasury = read(None);
    assert_eq!(treasury.month, books.months[0].label);
    assert_eq!(treasury.unreported, "");
    assert_eq!(
        [
            &treasury.opening,
            &treasury.total_in,
            &treasury.total_out,
            &treasury.closing
        ],
        ["₱1,000.00", "₱1,234.50", "₱2,234.50", "₱0.00"]
    );
    let deposited = &treasury.lines[1];
    assert_eq!(
        (deposited.received.as_str(), deposited.paid.as_str()),
        ("", "₱2,234.50")
    );
    let bank = read(Some(books.accounts[0].id));
    // The deposit raises cash in bank by what it took from cash in treasury.
    assert_eq!(bank.lines[0].received, deposited.paid);
    assert_eq!(bank.lines[1].particulars, "National Tax Allotment");
    assert_eq!(
        [&bank.opening, &bank.total_in, &bank.closing],
        ["₱50,000.00", "₱102,234.50", "₱152,234.50"]
    );
}

#[test]
fn an_unreported_receipt_is_noted_above_the_book() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    prepare(&mut s, now);
    start_books(&mut s, now);
    login(&mut s, "treasurer", now);
    let month_id = this_month(&mut s, now);
    let c = &mut s.context;
    let cancel = CancelDepositRequest {
        id: 1,
        reason: "x".into(),
    };
    commands::cancel_deposit(c, cancel, now).unwrap();
    let cancel = CancelRcdRequest {
        id: 1,
        reason: "x".into(),
    };
    commands::cancel_rcd(c, cancel, now).unwrap();
    let request = CashbookRequest {
        month_id,
        bank_account_id: None,
    };
    let book = commands::get_cashbook(c, request, now).unwrap();
    assert_eq!(
        book.unreported,
        "1 receipt of ₱1,234.50 is not in an RCD yet, so it is not in this book."
    );
    assert_eq!((book.lines.len(), book.closing.as_str()), (0, "₱1,000.00"));
}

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
