//! The disbursement commands (M6-04, M6-07, decision 0021) through the
//! command guard, exactly as the Tauri shell calls them: session, then
//! feature, then permission, then the service. Synthetic data, temporary
//! folders and an in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

mod books;

use books::{HASHER, PASSWORD, Setup, setup};
use tempfile::TempDir;
use treasurer_core::auth::Moment;
use treasurer_core::budget::{BudgetItemDetails, Ordinance};
use treasurer_core::{Edition, Entitlements, Feature, Permission, Role};
use treasurer_storage::budget::{
    post_budget, save_budget_item, save_ordinance, start_annual_budget,
};
use treasurer_storage::commands::{
    self, CancelVoucherRequest, CommandContext, CommandErrorKind, ListChecksRequest,
    ListVouchersRequest, LoginRequest, ReplaceCheckRequest, Secret, VoucherFormRequest,
    VoucherIdRequest, VoucherLineRequest, VoucherRequest, table,
};
use treasurer_storage::users::create_user;
use treasurer_storage::{Authenticator, NewUser};

const COMMANDS: [(&str, Permission); 8] = [
    ("get_voucher_form", Permission::DisbursementsPost),
    ("list_vouchers", Permission::ReportsView),
    ("preview_voucher", Permission::DisbursementsPost),
    ("post_voucher", Permission::DisbursementsPost),
    ("get_voucher", Permission::ReportsView),
    ("replace_check", Permission::ChecksPost),
    ("cancel_voucher", Permission::TransactionsCancel),
    ("list_checks", Permission::ReportsView),
];

struct App {
    _dir: TempDir,
    context: CommandContext,
    now: Moment,
}

/// Open since January 2028 with ₱5,000.00 in the bank, and ₱9,000.00 for
/// office supplies in the 2028 budget. One user per role.
fn app(licensed: Entitlements) -> App {
    let mut s = setup();
    s.open("2028-01-01", 0, [500_000, 0]);
    let year = s.count("SELECT id FROM fiscal_years WHERE year = 2028");
    let id = start_annual_budget(&mut s.db, &s.treasurer, year, s.now).unwrap();
    let ordinance = Ordinance {
        number: "Ordinance 1".into(),
        date: "2027-10-15".into(),
    };
    save_ordinance(&mut s.db, &s.treasurer, id, &ordinance, None).unwrap();
    let item = BudgetItemDetails {
        account_id: s.count("SELECT id FROM accounts WHERE code = '5-02-030'"),
        fund_id: s.count("SELECT id FROM funds WHERE code = 'GF'"),
        expense_class: "mooe".into(),
        amount: "9,000.00".into(),
        reduces: false,
    };
    save_budget_item(&mut s.db, &s.treasurer, id, None, &item).unwrap();
    post_budget(&mut s.db, &s.treasurer, id, s.now).unwrap();
    signed_out(s, licensed)
}

/// The database of `s` behind the command guard, with nobody signed in.
fn signed_out(mut s: Setup, licensed: Entitlements) -> App {
    // An Encoder or Viewer can no longer be created (decision 0011), so this
    // makes accounts like the ones from before that decision.
    for role in [Role::Encoder, Role::Viewer] {
        let new = NewUser {
            username: role.key(),
            full_name: "Synthetic Person",
            role: Role::Treasurer,
            password: PASSWORD,
        };
        let id = create_user(&mut s.db, &HASHER, &s.admin, &new)
            .unwrap()
            .user
            .id;
        s.db.connection()
            .execute(
                "UPDATE users SET role_id = (SELECT id FROM roles WHERE key = ?1) WHERE id = ?2",
                (role.key(), id),
            )
            .unwrap();
    }
    s.db.connection()
        .execute("UPDATE users SET must_change_password = 0", [])
        .unwrap();
    App {
        _dir: s._dir,
        context: CommandContext::new(Some(s.db), Authenticator::new(HASHER), licensed),
        now: Moment {
            utc: s.now,
            ..Moment::now()
        },
    }
}

fn standard() -> Entitlements {
    Entitlements::for_edition(Edition::Standard)
}

fn login(app: &mut App, username: &str) {
    let request = LoginRequest {
        username: username.to_owned(),
        password: Secret::new(PASSWORD),
    };
    commands::login(&mut app.context, request, app.now).unwrap();
}

fn logout(app: &mut App) {
    commands::logout(&mut app.context, app.now).unwrap();
}

fn count(app: &mut App, sql: &str) -> i64 {
    app.context
        .database_mut()
        .unwrap()
        .connection()
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

fn voucher(check: &str, amount: &str) -> VoucherRequest {
    VoucherRequest {
        date: "2028-02-10".into(),
        supplier_id: None,
        payee_name: "Juan Synthetic".into(),
        payee_address: "Purok 1".into(),
        payee_tin: String::new(),
        particulars: "Synthetic payment".into(),
        bank_account_id: 1,
        check_number: check.into(),
        lines: vec![VoucherLineRequest {
            item_id: 1,
            amount: amount.into(),
        }],
    }
}

fn form(date: &str) -> VoucherFormRequest {
    VoucherFormRequest { date: date.into() }
}

fn search(query: &str) -> ListVouchersRequest {
    ListVouchersRequest {
        query: query.into(),
        page: 1,
    }
}

const ALL_CHECKS: ListChecksRequest = ListChecksRequest {
    bank_account_id: None,
    month_id: None,
    page: 1,
};

fn replace(check: &str) -> ReplaceCheckRequest {
    ReplaceCheckRequest {
        id: 1,
        check_number: check.into(),
        reason: "Torn".into(),
    }
}

fn cancel() -> CancelVoucherRequest {
    CancelVoucherRequest {
        id: 1,
        reason: "Wrong payee".into(),
    }
}

/// Calls every command once, in the order of `COMMANDS`: the error kind, or
/// `None`. They all succeed for the Treasurer.
fn every_command(app: &mut App) -> [Option<CommandErrorKind>; 8] {
    let (c, now) = (&mut app.context, app.now);
    let id = || VoucherIdRequest { id: 1 };
    [
        commands::get_voucher_form(c, form(""), now).err(),
        commands::list_vouchers(c, search(""), now).err(),
        commands::preview_voucher(c, voucher("1", "1.00"), now).err(),
        commands::post_voucher(c, voucher("1", "1.00"), now).err(),
        commands::get_voucher(c, id(), now).err(),
        commands::replace_check(c, replace("2"), now).err(),
        commands::cancel_voucher(c, cancel(), now).err(),
        commands::list_checks(c, ALL_CHECKS, now).err(),
    ]
    .map(|error| error.map(|error| error.kind))
}

const WRITTEN: &str = "SELECT (SELECT count(*) FROM vouchers) * 1000 \
     + (SELECT count(*) FROM checks) * 100 \
     + (SELECT count(*) FROM checks WHERE status = 'issued')";

#[test]
fn every_command_is_in_the_table_with_its_feature_and_permission() {
    for (name, expected) in COMMANDS {
        let spec = table::COMMANDS
            .iter()
            .find(|spec| spec.name == name)
            .unwrap();
        let commands::Access::Permitted {
            feature,
            permission,
        } = spec.access
        else {
            panic!("{name} is {:?}", spec.access);
        };
        assert_eq!(feature, Feature::DisbursementsMonitoring, "{name}");
        assert_eq!(permission, expected, "{name}");
        let writes = matches!(name, "post_voucher" | "replace_check" | "cancel_voucher");
        assert_eq!(spec.counts_as_activity, writes, "{name}");
    }
}

#[test]
fn each_role_does_exactly_what_the_matrix_allows_with_the_ui_bypassed() {
    for licensed in [standard(), standard().with_all_switched_on()] {
        let mut app = app(licensed);
        let audit = "SELECT count(*) FROM audit_log";
        let before = count(&mut app, audit);
        assert_eq!(
            every_command(&mut app),
            [Some(CommandErrorKind::NotSignedIn); 8]
        );
        assert_eq!(count(&mut app, audit), before);

        for role in [Role::Administrator, Role::Viewer] {
            let username = if role == Role::Viewer {
                "viewer"
            } else {
                "admin"
            };
            login(&mut app, username);
            for ((name, permission), kind) in COMMANDS.into_iter().zip(every_command(&mut app)) {
                let expected = if role.allows(permission) {
                    // There is no voucher to read yet.
                    (name == "get_voucher").then_some(CommandErrorKind::Failed)
                } else {
                    Some(CommandErrorKind::PermissionDenied)
                };
                assert_eq!(kind, expected, "{username}: {name}");
                assert_eq!(
                    role.allows(permission),
                    permission == Permission::ReportsView
                );
            }
            logout(&mut app);
        }
        assert_eq!(count(&mut app, WRITTEN), 0);
        login(&mut app, "treasurer");
        assert_eq!(every_command(&mut app), [None; 8]);
        assert_eq!(
            count(&mut app, WRITTEN),
            1_200,
            "one voucher, two checks, none issued"
        );
    }
}

#[test]
fn a_license_without_disbursements_blocks_every_command() {
    let others = Entitlements::licensed([Feature::FundsMonitoring, Feature::BudgetMonitoring]);
    for licensed in [Entitlements::platform_only(), others.with_all_switched_on()] {
        let mut app = app(licensed);
        for username in ["treasurer", "admin"] {
            login(&mut app, username);
            assert_eq!(
                every_command(&mut app),
                [Some(CommandErrorKind::FeatureUnavailable); 8],
                "{username}"
            );
            logout(&mut app);
        }
        assert_eq!(count(&mut app, WRITTEN), 0);
    }
}

#[test]
fn a_read_only_session_reads_vouchers_and_saves_nothing() {
    let mut app = app(standard());
    login(&mut app, "treasurer");
    commands::post_voucher(&mut app.context, voucher("9", "1.00"), app.now).unwrap();
    let db = app.context.database_mut().unwrap();
    db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!db.verify_audit_chain().unwrap().status().is_intact());
    let before = count(&mut app, WRITTEN);
    for ((name, _), kind) in COMMANDS.into_iter().zip(every_command(&mut app)) {
        let writes = matches!(name, "post_voucher" | "replace_check" | "cancel_voucher");
        let expected = writes.then_some(CommandErrorKind::ReadOnly);
        assert_eq!(kind, expected, "{name}");
    }
    assert_eq!(count(&mut app, WRITTEN), before);
}

#[test]
fn the_form_says_what_to_set_up_first() {
    let mut app = signed_out(setup(), standard());
    login(&mut app, "treasurer");
    let info = commands::get_voucher_form(&mut app.context, form(""), app.now).unwrap();
    assert!(
        info.not_ready.contains("opening balances"),
        "{}",
        info.not_ready
    );
    assert_eq!(
        info.items_note,
        "No budget is posted for 2028. Post it first, on the Budget page."
    );
    let error = commands::get_voucher_form(&mut app.context, form("2028-02-31"), app.now);
    assert_eq!(error.unwrap_err().kind, CommandErrorKind::Failed);
}

#[test]
fn the_treasurer_posts_and_the_administrator_only_reads() {
    let mut app = app(standard());
    login(&mut app, "treasurer");
    let (c, now) = (&mut app.context, app.now);
    let info = commands::get_voucher_form(c, form(""), now).unwrap();
    assert_eq!(
        (info.not_ready.as_str(), info.items_note.as_str()),
        ("", "")
    );
    assert_eq!(
        (info.today.as_str(), info.earliest.as_str(), info.max_lines),
        ("2028-02-28", "2028-01-01", 10)
    );
    assert_eq!(
        info.items[0].label,
        "5-02-030 Office Supplies Expenses (GF): ₱9,000.00 left"
    );
    let preview = commands::preview_voucher(c, voucher("1", "5,000.00"), now).unwrap();
    assert_eq!(
        (preview.total.as_str(), preview.warning.as_str()),
        ("₱5,000.00", "")
    );
    let preview = commands::preview_voucher(c, voucher("1", "5,000.01"), now).unwrap();
    assert!(
        preview.warning.contains("can cover: ₱5,000.00"),
        "{}",
        preview.warning
    );
    let error = commands::post_voucher(c, voucher("1", "9,000.01"), now).unwrap_err();
    assert!(
        error.message.contains("only ₱9,000.00 left to obligate"),
        "{}",
        error.message
    );
    // The warning does not stop it.
    let posted = commands::post_voucher(c, voucher("1", "5,000.01"), now).unwrap();
    assert_eq!(posted.voucher.number, "2028-02-0001");
    assert!(posted.can_cancel && posted.can_replace_check);
    assert_eq!(posted.voucher.status, "Posted");
    let replaced = commands::replace_check(c, replace("2"), now).unwrap();
    assert_eq!(replaced.voucher.check_number, "2");
    let checks: Vec<_> = replaced
        .checks
        .iter()
        .map(|check| {
            (
                check.number.as_str(),
                check.status.as_str(),
                check.reason.as_str(),
            )
        })
        .collect();
    assert_eq!(checks, [("1", "Cancelled", "Torn"), ("2", "Issued", "")]);
    assert!(
        commands::list_vouchers(c, search("juan"), now)
            .unwrap()
            .can_post
    );
    logout(&mut app);

    login(&mut app, "admin");
    let (c, now) = (&mut app.context, app.now);
    let listed = commands::list_vouchers(c, search(""), now).unwrap();
    assert!(!listed.can_post);
    assert_eq!(listed.vouchers[0].total, "₱5,000.01");
    let read = commands::get_voucher(c, VoucherIdRequest { id: 1 }, now).unwrap();
    assert!(!read.can_cancel && !read.can_replace_check);
    assert_eq!(read.lines, replaced.lines);
    let register = commands::list_checks(c, ALL_CHECKS, now).unwrap();
    assert_eq!((register.issued, register.cancelled), (1, 1));
    assert_eq!(register.issued_total, "₱5,000.01");
    assert_eq!(register.accounts.len(), 2);
    assert_eq!(register.months[0].label, "February 2028");
    logout(&mut app);

    login(&mut app, "treasurer");
    let cancelled = commands::cancel_voucher(&mut app.context, cancel(), app.now).unwrap();
    assert_eq!(
        (
            cancelled.voucher.status.as_str(),
            cancelled.voucher.reason.as_str()
        ),
        ("Cancelled", "Wrong payee")
    );
    assert!(!cancelled.can_cancel && !cancelled.can_replace_check);
}

#[test]
fn the_menu_shows_disbursements_to_who_reads_reports() {
    let mut app = app(standard());
    for username in ["admin", "treasurer"] {
        login(&mut app, username);
        let menu = commands::get_session(&mut app.context, app.now)
            .unwrap()
            .menu;
        assert!(
            menu.iter().any(|entry| entry.key == "disbursements"),
            "{username}"
        );
        logout(&mut app);
    }
}
