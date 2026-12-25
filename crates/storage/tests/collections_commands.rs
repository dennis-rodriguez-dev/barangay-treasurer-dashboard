//! The Collections commands (M2, decisions 0015 and 0016) through the command guard,
//! exactly as the Tauri shell calls them: session, then feature, then
//! permission, then the service. Each rule runs with the default
//! entitlements and with every feature on. Synthetic data, temporary folders
//! and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{
    Edition, Entitlements, Feature, Permission, Role, format_iso_date, ph_date_of,
};
use treasurer_storage::commands::{
    self, CancelRcdRequest, CancelReceiptRequest, CancelUnusedReceiptRequest, CommandContext,
    CommandError, CommandErrorKind, CorrectReceiptRequest, CreateBookletRequest,
    CreateFiscalYearRequest, ListRcdsRequest, ListReceiptsRequest, LoginRequest,
    PostReceiptRequest, PreviewReceiptRequest, RcdIdRequest, RcdRequest, ReceiptLineRequest,
    ReceiptRequest, SaveBarangayProfileRequest, SaveSignatoriesRequest, Secret,
    UpdateBookletRequest, table,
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

fn booklet(series: &str, now: Moment) -> CreateBookletRequest {
    CreateBookletRequest {
        series: series.into(),
        first: "0051".into(),
        last: "0100".into(),
        next: String::new(),
        received_on: today(now),
    }
}

fn receipt(number: &str, amount: &str, now: Moment) -> ReceiptRequest {
    ReceiptRequest {
        booklet_id: 1,
        number: number.into(),
        date: today(now),
        payor: "Synthetic Payor".into(),
        payment_mode: "cash".into(),
        check_bank: String::new(),
        check_number: String::new(),
        check_date: String::new(),
        lines: vec![ReceiptLineRequest {
            account_id: 1,
            fund_id: 1,
            amount: amount.into(),
        }],
    }
}

fn up_to(now: Moment) -> RcdRequest {
    RcdRequest { to: today(now) }
}

fn cancel_first_rcd() -> CancelRcdRequest {
    CancelRcdRequest {
        id: 1,
        reason: "Wrong date".into(),
    }
}

fn everything() -> ListReceiptsRequest {
    ListReceiptsRequest {
        query: String::new(),
        from: String::new(),
        to: String::new(),
        page: 1,
    }
}

/// The Administrator's profile, then the Treasurer's set-up steps: fiscal
/// year, funds and accounts.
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
    commands::logout(&mut s.context, now).unwrap();
}

/// Calls every new command once and returns each one's error kind, or
/// `None` where it succeeded. On a prepared database they all succeed for
/// the Treasurer.
fn every_command(s: &mut Setup, now: Moment) -> Vec<(&'static str, Option<CommandErrorKind>)> {
    fn outcome<T>(result: Result<T, CommandError>) -> Option<CommandErrorKind> {
        result.err().map(|error| error.kind)
    }
    let c = &mut s.context;
    vec![
        (
            "create_or_booklet",
            outcome(commands::create_or_booklet(c, booklet("", now), now)),
        ),
        (
            "update_or_booklet",
            outcome(commands::update_or_booklet(
                c,
                UpdateBookletRequest {
                    id: 1,
                    series: "A".into(),
                    first: "0051".into(),
                    last: "0100".into(),
                    next: String::new(),
                    received_on: today(now),
                },
                now,
            )),
        ),
        (
            "list_or_booklets",
            outcome(commands::list_or_booklets(c, now)),
        ),
        (
            "get_receipt_form",
            outcome(commands::get_receipt_form(c, now)),
        ),
        (
            "preview_receipt",
            outcome(commands::preview_receipt(
                c,
                PreviewReceiptRequest {
                    receipt: receipt("51", "50", now),
                    replaces: None,
                },
                now,
            )),
        ),
        (
            "post_receipt",
            outcome(commands::post_receipt(
                c,
                PostReceiptRequest {
                    receipt: receipt("51", "50", now),
                    allow_skipped: false,
                },
                now,
            )),
        ),
        (
            "correct_receipt",
            outcome(commands::correct_receipt(
                c,
                CorrectReceiptRequest {
                    id: 1,
                    receipt: receipt("51", "60", now),
                    reason: "Typing mistake".into(),
                    allow_skipped: false,
                },
                now,
            )),
        ),
        (
            "cancel_receipt",
            outcome(commands::cancel_receipt(
                c,
                CancelReceiptRequest {
                    id: 2,
                    reason: "Payor left".into(),
                },
                now,
            )),
        ),
        (
            "cancel_unused_receipt",
            outcome(commands::cancel_unused_receipt(
                c,
                CancelUnusedReceiptRequest {
                    booklet_id: 1,
                    number: "52".into(),
                    date: today(now),
                    reason: "Torn form".into(),
                    allow_skipped: false,
                },
                now,
            )),
        ),
        (
            "list_receipts",
            outcome(commands::list_receipts(c, everything(), now)),
        ),
        ("get_rcd_form", outcome(commands::get_rcd_form(c, now))),
        (
            "preview_rcd",
            outcome(commands::preview_rcd(c, up_to(now), now)),
        ),
        ("post_rcd", outcome(commands::post_rcd(c, up_to(now), now))),
        (
            "get_rcd",
            outcome(commands::get_rcd(c, RcdIdRequest { id: 1 }, now)),
        ),
        (
            "list_rcds",
            outcome(commands::list_rcds(c, ListRcdsRequest { page: 1 }, now)),
        ),
        (
            "cancel_rcd",
            outcome(commands::cancel_rcd(c, cancel_first_rcd(), now)),
        ),
    ]
}

fn stored(s: &mut Setup) -> i64 {
    count(
        s,
        "SELECT (SELECT count(*) FROM or_booklets) + (SELECT count(*) FROM official_receipts) \
         + (SELECT count(*) FROM rcds)",
    )
}

#[test]
fn every_command_is_in_the_table_with_its_feature_and_permission() {
    for (spec, permission, activity) in [
        (&table::LIST_OR_BOOKLETS, Permission::CollectionsPost, false),
        (&table::CREATE_OR_BOOKLET, Permission::CollectionsPost, true),
        (&table::UPDATE_OR_BOOKLET, Permission::CollectionsPost, true),
        (&table::GET_RECEIPT_FORM, Permission::CollectionsPost, false),
        (&table::LIST_RECEIPTS, Permission::CollectionsPost, false),
        (&table::PREVIEW_RECEIPT, Permission::CollectionsPost, false),
        (&table::POST_RECEIPT, Permission::CollectionsPost, true),
        (&table::CANCEL_RECEIPT, Permission::TransactionsCancel, true),
        (
            &table::CANCEL_UNUSED_RECEIPT,
            Permission::TransactionsCancel,
            true,
        ),
        (
            &table::CORRECT_RECEIPT,
            Permission::TransactionsCancel,
            true,
        ),
        (&table::GET_RCD_FORM, Permission::CollectionsPost, false),
        (&table::LIST_RCDS, Permission::CollectionsPost, false),
        (&table::PREVIEW_RCD, Permission::CollectionsPost, false),
        (&table::GET_RCD, Permission::CollectionsPost, false),
        (&table::POST_RCD, Permission::CollectionsPost, true),
        (&table::CANCEL_RCD, Permission::TransactionsCancel, true),
    ] {
        assert!(table::COMMANDS.contains(spec), "{}", spec.name);
        assert_eq!(
            spec.access,
            commands::Access::Permitted {
                feature: Feature::CollectionsReceipts,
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
                if role.allows(permission) {
                    // The Encoder can't correct, so its receipt 2 never
                    // exists; it never gets that far either.
                    assert_eq!(outcome, None, "{name} {role:?} {command}");
                } else {
                    assert_eq!(
                        outcome,
                        Some(CommandErrorKind::PermissionDenied),
                        "{name} {role:?} {command}"
                    );
                }
            }
            if matches!(role, Role::Administrator | Role::Viewer) {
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
fn a_license_without_collections_blocks_every_command() {
    for entitlements in [
        Entitlements::platform_only(),
        Entitlements::licensed([Feature::FundsMonitoring]).with_all_switched_on(),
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
    fn kind<T>(result: Result<T, CommandError>) -> CommandErrorKind {
        result.err().unwrap().kind
    }
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    prepare(&mut s, now);
    login(&mut s, "treasurer", now);
    // Booklet 1 has receipt 0051, in RCD 1, and 0052, not reported yet;
    // booklet 2 is unused.
    commands::create_or_booklet(&mut s.context, booklet("", now), now).unwrap();
    let post = |number: &str| PostReceiptRequest {
        receipt: receipt(number, "50", now),
        allow_skipped: false,
    };
    commands::post_receipt(&mut s.context, post("51"), now).unwrap();
    commands::post_rcd(&mut s.context, up_to(now), now).unwrap();
    commands::post_receipt(&mut s.context, post("52"), now).unwrap();
    commands::create_or_booklet(&mut s.context, booklet("B", now), now).unwrap();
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

    let c = &mut s.context;
    commands::list_or_booklets(c, now).unwrap();
    commands::get_receipt_form(c, now).unwrap();
    commands::list_receipts(c, everything(), now).unwrap();
    commands::preview_receipt(
        c,
        PreviewReceiptRequest {
            receipt: receipt("53", "50", now),
            replaces: None,
        },
        now,
    )
    .unwrap();

    commands::get_rcd_form(c, now).unwrap();
    commands::list_rcds(c, ListRcdsRequest { page: 1 }, now).unwrap();
    commands::preview_rcd(c, up_to(now), now).unwrap();

    let update = UpdateBookletRequest {
        id: 2,
        series: "D".into(),
        first: "0051".into(),
        last: "0100".into(),
        next: String::new(),
        received_on: today(now),
    };
    let correct = CorrectReceiptRequest {
        id: 2,
        receipt: receipt("52", "60", now),
        reason: "Typing mistake".into(),
        allow_skipped: false,
    };
    let cancel = CancelReceiptRequest {
        id: 2,
        reason: "Payor left".into(),
    };
    let unused = CancelUnusedReceiptRequest {
        booklet_id: 1,
        number: "53".into(),
        date: today(now),
        reason: "Torn form".into(),
        allow_skipped: false,
    };
    for (name, kind) in [
        (
            "create_or_booklet",
            kind(commands::create_or_booklet(c, booklet("C", now), now)),
        ),
        (
            "update_or_booklet",
            kind(commands::update_or_booklet(c, update, now)),
        ),
        (
            "post_receipt",
            kind(commands::post_receipt(c, post("53"), now)),
        ),
        (
            "correct_receipt",
            kind(commands::correct_receipt(c, correct, now)),
        ),
        (
            "cancel_receipt",
            kind(commands::cancel_receipt(c, cancel, now)),
        ),
        (
            "cancel_unused_receipt",
            kind(commands::cancel_unused_receipt(c, unused, now)),
        ),
        ("post_rcd", kind(commands::post_rcd(c, up_to(now), now))),
        (
            "cancel_rcd",
            kind(commands::cancel_rcd(c, cancel_first_rcd(), now)),
        ),
    ] {
        assert_eq!(kind, CommandErrorKind::ReadOnly, "{name}");
    }
    assert_eq!(stored(&mut s), 5);
    assert_eq!(
        count(
            &mut s,
            "SELECT count(*) FROM official_receipts WHERE status = 'posted'"
        ),
        2
    );
    assert_eq!(
        count(&mut s, "SELECT count(*) FROM rcds WHERE status = 'posted'"),
        1
    );
}

#[test]
fn the_form_says_what_to_set_up_first() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    let not_ready = |s: &mut Setup| {
        commands::get_receipt_form(&mut s.context, now)
            .unwrap()
            .not_ready
    };
    assert!(not_ready(&mut s).contains("fiscal year"));
    let year = today(now)[..4].parse().unwrap();
    commands::create_fiscal_year(&mut s.context, CreateFiscalYearRequest { year }, now).unwrap();
    assert!(not_ready(&mut s).contains("fund"));
    commands::load_fund_template(&mut s.context, now).unwrap();
    assert!(not_ready(&mut s).contains("income account"));
    commands::load_account_seed(&mut s.context, now).unwrap();
    assert!(not_ready(&mut s).contains("booklet"));
    commands::create_or_booklet(&mut s.context, booklet("", now), now).unwrap();

    let form = commands::get_receipt_form(&mut s.context, now).unwrap();
    assert_eq!(form.not_ready, "");
    assert_eq!(form.today, today(now));
    assert_eq!(form.booklets[0].label, "0051 to 0100");
    assert_eq!(form.booklets[0].next, "0051");
    assert_eq!(form.default_fund_id, Some(form.funds[0].id));
    assert!(form.funds[0].label.starts_with("GF "));
    // Income accounts only.
    assert!(form.accounts.iter().all(|a| a.label.starts_with("4-")));
}

#[test]
fn the_treasurer_sees_formatted_receipts_and_booklets() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    prepare(&mut s, now);
    login(&mut s, "treasurer", now);
    commands::create_or_booklet(&mut s.context, booklet("A", now), now).unwrap();
    // The booklet in use is offered before an unused one.
    commands::create_or_booklet(&mut s.context, booklet("B", now), now).unwrap();
    let preview = commands::preview_receipt(
        &mut s.context,
        PreviewReceiptRequest {
            receipt: ReceiptRequest {
                booklet_id: 2,
                ..receipt("0053", "1,234.5", now)
            },
            replaces: None,
        },
        now,
    )
    .unwrap();
    assert_eq!(preview.number, "0053 B");
    assert_eq!(preview.total, "₱1,234.50");
    assert_eq!(preview.skipped, "0051 B to 0052 B");
    assert_eq!(preview.lines[0].amount, "₱1,234.50");

    commands::post_receipt(
        &mut s.context,
        PostReceiptRequest {
            receipt: ReceiptRequest {
                booklet_id: 2,
                ..receipt("0053", "1,234.5", now)
            },
            allow_skipped: true,
        },
        now,
    )
    .unwrap();
    let form = commands::get_receipt_form(&mut s.context, now).unwrap();
    assert_eq!(form.booklets[0].id, 2);
    assert_eq!(form.booklets[0].next, "0054");
    assert!(form.booklets[0].label.contains("missing 0051 B to 0052 B"));

    let list = commands::list_receipts(&mut s.context, everything(), now).unwrap();
    let row = &list.receipts[0];
    assert_eq!(
        (row.total.as_str(), row.status.as_str(), row.can_change),
        ("₱1,234.50", "Posted", true)
    );
    // The form gets back exactly what a correction can send again.
    assert_eq!(row.form.lines[0].amount, "1,234.50");
    assert_eq!(row.form.number, "0053");
    let id = row.id;
    commands::cancel_receipt(
        &mut s.context,
        CancelReceiptRequest {
            id,
            reason: "Void".into(),
        },
        now,
    )
    .unwrap();
    let list = commands::list_receipts(&mut s.context, everything(), now).unwrap();
    let row = &list.receipts[0];
    // It counts as zero, and what was recorded stays readable.
    assert_eq!(
        (row.total.as_str(), row.status.as_str(), row.can_change),
        ("₱0.00", "Cancelled", false)
    );
    assert_eq!(row.lines[0].amount, "₱1,234.50");

    let booklets = commands::list_or_booklets(&mut s.context, now).unwrap();
    let b = booklets.booklets.iter().find(|b| b.id == 2).unwrap();
    assert_eq!(
        (b.status.as_str(), b.remaining.as_str(), b.missing.as_str()),
        ("In use", "49", "0051 B to 0052 B")
    );
    assert_eq!(b.next_number, "0054 B");
}

#[test]
fn the_treasurer_sees_a_formatted_rcd() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let now = Moment::now();
    prepare(&mut s, now);
    login(&mut s, "treasurer", now);
    let c = &mut s.context;
    commands::create_or_booklet(c, booklet("", now), now).unwrap();
    let form = commands::get_rcd_form(c, now).unwrap();
    assert!(!form.ready && form.latest.is_empty());
    let post = PostReceiptRequest {
        receipt: receipt("51", "1,234.5", now),
        allow_skipped: false,
    };
    commands::post_receipt(c, post, now).unwrap();
    let form = commands::get_rcd_form(c, now).unwrap();
    assert!(form.ready && form.waiting.starts_with("1 unreported receipt,"));
    assert_eq!((&form.earliest, &form.latest), (&today(now), &today(now)));

    let preview = commands::preview_rcd(c, up_to(now), now).unwrap();
    assert!(preview.blocked.is_empty());
    let posted = commands::post_rcd(c, up_to(now), now).unwrap();
    assert_eq!(posted.report, preview.report);
    assert_eq!(
        commands::get_rcd(c, RcdIdRequest { id: posted.rcd.id }, now).unwrap(),
        posted
    );
    assert_eq!(
        (posted.rcd.status.as_str(), posted.rcd.total.as_str()),
        ("Posted", "₱1,234.50")
    );
    assert!(posted.rcd.can_cancel && posted.rcd.number.ends_with("-0001"));
    let report = &posted.report;
    assert_eq!(report.treasurer_name, "Tess Treasurer");
    assert_eq!(
        (report.cash.as_str(), report.check.as_str()),
        ("₱1,234.50", "₱0.00")
    );
    let balance = &report.booklets[0];
    assert_eq!(balance.beginning.quantity, "");
    assert_eq!(
        (
            balance.received.quantity.as_str(),
            balance.issued.numbers.as_str(),
            balance.ending.numbers.as_str()
        ),
        ("50", "0051", "0052 to 0100")
    );

    // The receipt shows its RCD and can't be changed any more.
    let row = commands::list_receipts(c, everything(), now)
        .unwrap()
        .receipts
        .remove(0);
    assert_eq!((row.can_change, &row.rcd), (false, &posted.rcd.number));

    commands::cancel_rcd(c, cancel_first_rcd(), now).unwrap();
    let list = commands::list_rcds(c, ListRcdsRequest { page: 1 }, now).unwrap();
    assert_eq!(
        (list.rcds[0].status.as_str(), list.rcds[0].can_cancel),
        ("Cancelled", false)
    );
    let row = commands::list_receipts(c, everything(), now)
        .unwrap()
        .receipts
        .remove(0);
    assert!(row.can_change && row.rcd.is_empty());
}

#[test]
fn reading_collections_does_not_postpone_the_auto_lock() {
    let mut s = setup(Entitlements::for_edition(Edition::Standard));
    let start = Moment::now();
    login(&mut s, "treasurer", start);
    let at = |minutes: u64| start.later(std::time::Duration::from_secs(minutes * 60));
    for minute in [3, 6, 9] {
        commands::list_receipts(&mut s.context, everything(), at(minute)).unwrap();
        commands::list_or_booklets(&mut s.context, at(minute)).unwrap();
        commands::get_receipt_form(&mut s.context, at(minute)).unwrap();
        commands::get_rcd_form(&mut s.context, at(minute)).unwrap();
        commands::list_rcds(&mut s.context, ListRcdsRequest { page: 1 }, at(minute)).unwrap();
    }
    assert_eq!(
        commands::list_or_booklets(&mut s.context, at(11))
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
