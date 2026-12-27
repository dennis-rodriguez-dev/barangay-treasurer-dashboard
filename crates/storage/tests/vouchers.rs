//! Disbursement vouchers and checks (M6-03, decision 0021): posting,
//! cancelling, the budget limit on every date, and what SQLite itself
//! refuses. Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used)]

mod books;

use books::{Setup, amount, setup};
use treasurer_core::Money;
use treasurer_core::auth::HashCost;
use treasurer_core::budget::{BudgetItemDetails, FundingSource, Ordinance};
use treasurer_core::disbursements::{
    PayeeDetails, SupplierDetails, VoucherDetails, VoucherLineDetails,
};
use treasurer_storage::backup::{BACKUP_HEADER_BYTES, BackupHeader, create_backup};
use treasurer_storage::bank_accounts::{list_bank_accounts, set_bank_account_active};
use treasurer_storage::budget::{
    cancel_budget, continuing_items, discard_draft, post_budget, save_budget_item, save_ordinance,
    set_continuing, start_annual_budget, start_supplemental_budget,
};
use treasurer_storage::cashbook::Book;
use treasurer_storage::checks::{
    CHECK_PAGE_SIZE, CheckFilter, CheckRegister, checks_of, list_checks, replace_check,
};
use treasurer_storage::saob::{Saob, SaobPart, get_saob};
use treasurer_storage::suppliers::{create_supplier, set_supplier_active, update_supplier};
use treasurer_storage::vouchers::{
    VOUCHER_PAGE_SIZE, available, cancel_voucher, chargeable_items, get_voucher, list_vouchers,
    post_voucher, preview_voucher,
};
use treasurer_storage::{
    DATABASE_FILE_NAME, Database, MemoryKeyProvider, StorageError, StorageResult,
};

const HONORARIA: (&str, &str, &str) = ("5-01-010", "GF", "ps");
const SUPPLIES: (&str, &str, &str) = ("5-02-030", "GF", "mooe");
const BUILDINGS: (&str, &str, &str) = ("5-04-010", "DF", "co");

type Item = (&'static str, &'static str, &'static str);

/// A posted budget of `year` in centavos, annual if `source` is `None`.
fn budget(
    s: &mut Setup,
    year: i32,
    date: &str,
    source: Option<FundingSource>,
    items: &[(Item, i64)],
) -> i64 {
    let id = draft(s, year, date, source, items);
    post_budget(&mut s.db, &s.treasurer, id, s.now).unwrap();
    id
}

fn draft(
    s: &mut Setup,
    year: i32,
    date: &str,
    source: Option<FundingSource>,
    items: &[(Item, i64)],
) -> i64 {
    let year = s.count(&format!("SELECT id FROM fiscal_years WHERE year = {year}"));
    let id = match source {
        None => start_annual_budget(&mut s.db, &s.treasurer, year, s.now),
        Some(_) => start_supplemental_budget(&mut s.db, &s.treasurer, year, s.now),
    }
    .unwrap();
    let ordinance = Ordinance {
        number: format!("Ordinance {id}"),
        date: date.into(),
    };
    save_ordinance(&mut s.db, &s.treasurer, id, &ordinance, source).unwrap();
    for ((account, fund, class), centavos) in items {
        let details = BudgetItemDetails {
            account_id: s.count(&format!("SELECT id FROM accounts WHERE code = '{account}'")),
            fund_id: s.count(&format!("SELECT id FROM funds WHERE code = '{fund}'")),
            expense_class: (*class).into(),
            amount: amount(centavos.abs()),
            reduces: *centavos < 0,
        };
        save_budget_item(&mut s.db, &s.treasurer, id, None, &details).unwrap();
    }
    id
}

/// Open since January 2027, with a 2027 budget: honoraria 600,000.00,
/// supplies 100,000.00 and buildings 200,000.00.
fn ready() -> Setup {
    let mut s = setup();
    s.open("2027-01-01", 0, [10_000_000, 0]);
    budget(
        &mut s,
        2027,
        "2026-10-15",
        None,
        &[
            (HONORARIA, 60_000_000),
            (SUPPLIES, 10_000_000),
            (BUILDINGS, 20_000_000),
        ],
    );
    s
}

fn item(s: &Setup, (account, fund, _): Item, year: i32) -> i64 {
    s.count(&format!(
        "SELECT x.id FROM appropriations x JOIN fiscal_years y ON y.id = x.fiscal_year_id \
         JOIN accounts a ON a.id = x.account_id JOIN funds f ON f.id = x.fund_id \
         WHERE a.code = '{account}' AND f.code = '{fund}' AND y.year = {year}"
    ))
}

fn details(s: &Setup, date: &str, check: &str, lines: &[(i64, i64)]) -> VoucherDetails {
    VoucherDetails {
        date: date.into(),
        payee: PayeeDetails::Typed {
            name: "Juan Synthetic".into(),
            address: "Purok 1".into(),
            tin: "123-456-789".into(),
        },
        particulars: "Synthetic payment".into(),
        bank_account_id: s.banks[0],
        check_number: check.into(),
        lines: lines
            .iter()
            .map(|(item, centavos)| VoucherLineDetails {
                appropriation_id: *item,
                amount: amount(*centavos),
            })
            .collect(),
    }
}

fn post(s: &mut Setup, details: &VoucherDetails) -> StorageResult<i64> {
    post_voucher(&mut s.db, &s.treasurer, details, s.now)
}

fn pay(s: &mut Setup, date: &str, check: &str, lines: &[(i64, i64)]) -> StorageResult<i64> {
    let details = details(s, date, check, lines);
    post(s, &details)
}

fn cancel(s: &mut Setup, id: i64) -> StorageResult<()> {
    cancel_voucher(&mut s.db, &s.treasurer, id, "Wrong payee", s.now)
}

/// Runs `change`, expects a refusal, and checks that nothing was written.
fn refused<T: std::fmt::Debug>(
    s: &mut Setup,
    change: impl FnOnce(&mut Setup) -> StorageResult<T>,
) -> String {
    const ROWS: &str = "SELECT (SELECT count(*) FROM vouchers) * 1000000 \
         + (SELECT count(*) FROM vouchers WHERE status = 'posted') * 10000 \
         + (SELECT count(*) FROM voucher_lines) + (SELECT count(*) FROM checks) \
         + (SELECT count(*) FROM checks WHERE status = 'issued') \
         + (SELECT count(*) FROM audit_log)";
    let before = s.count(ROWS);
    let error = change(s).unwrap_err();
    assert_eq!(s.count(ROWS), before, "{error}");
    error.to_string()
}

#[test]
fn a_voucher_is_posted_with_its_check_and_obligations() {
    let mut s = ready();
    let (honoraria, supplies) = (item(&s, HONORARIA, 2027), item(&s, SUPPLIES, 2027));
    let new = details(
        &s,
        "2027-03-10",
        "0001001",
        &[(honoraria, 4_000_000), (supplies, 500_050)],
    );
    let preview = preview_voucher(s.db.connection(), &new, s.now).unwrap();
    assert_eq!(preview.voucher.total, Money::from_centavos(4_500_050));
    let shown: Vec<(&str, i64)> = preview
        .items
        .iter()
        .map(|item| (item.label.as_str(), item.available.centavos()))
        .collect();
    assert_eq!(
        shown,
        [
            ("5-01-010 Honoraria (GF)", 60_000_000),
            ("5-02-030 Office Supplies Expenses (GF)", 10_000_000)
        ]
    );
    let id = post(&mut s, &new).unwrap();

    let stored: (String, i64, String, String) =
        s.db.connection()
            .query_row(
                "SELECT v.number, v.total_centavos, v.treasurer_name, c.check_number \
             FROM vouchers v JOIN checks c ON c.voucher_id = v.id \
             WHERE v.id = ?1 AND c.status = 'issued'",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
    assert_eq!(
        stored,
        (
            "2027-03-0001".into(),
            4_500_050,
            "Tess Treasurer".into(),
            "0001001".into()
        )
    );
    let left = available(s.db.connection(), supplies, "2027-03-10").unwrap();
    assert_eq!(left, Money::from_centavos(9_499_950));

    let (action, values) = s.last_audit();
    assert_eq!(action, "vouchers.post");
    for part in ["2027-03-0001", "Juan Synthetic", "0001001", "4500050"] {
        assert!(values.contains(part), "{part}: {values}");
    }
    assert!(s.chain_is_intact());
}

#[test]
fn a_cancelled_voucher_frees_its_budget_and_keeps_both_numbers() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    let id = pay(&mut s, "2027-03-10", "1001", &[(supplies, 10_000_000)]).unwrap();
    let message = refused(&mut s, |s| pay(s, "2027-03-11", "1002", &[(supplies, 1)]));
    assert!(message.contains("only ₱0.00 left"), "{message}");

    let reason = refused(&mut s, |s| {
        cancel_voucher(&mut s.db, &s.treasurer, id, " ", s.now)
    });
    assert!(reason.contains("required"), "{reason}");
    cancel(&mut s, id).unwrap();
    let (action, values) = s.last_audit();
    assert_eq!(action, "vouchers.cancel");
    assert!(values.contains("Wrong payee"), "{values}");
    assert_eq!(
        s.count("SELECT count(*) FROM checks WHERE status = 'cancelled'"),
        1
    );
    let again = refused(&mut s, |s| cancel(s, id));
    assert!(again.contains("already cancelled"), "{again}");

    // The check number stays used, whatever its zeros.
    let message = refused(&mut s, |s| {
        pay(s, "2027-03-11", "0001001", &[(supplies, 1)])
    });
    assert!(
        message.contains("already used by voucher 2027-03-0001"),
        "{message}"
    );
    let second = pay(&mut s, "2027-04-01", "1002", &[(supplies, 10_000_000)]).unwrap();
    let number: String =
        s.db.connection()
            .query_row("SELECT number FROM vouchers WHERE id = ?1", [second], |r| {
                r.get(0)
            })
            .unwrap();
    assert_eq!(number, "2027-04-0002", "the serial is never reused");
    // The same number on another bank account is another check.
    let honoraria = item(&s, HONORARIA, 2027);
    let mut other = details(&s, "2027-04-01", "1001", &[(honoraria, 1)]);
    other.bank_account_id = s.banks[1];
    post(&mut s, &other).unwrap();
}

#[test]
fn what_stops_a_voucher_is_said_plainly_and_nothing_is_saved() {
    let mut s = setup();
    budget(&mut s, 2027, "2026-10-15", None, &[(SUPPLIES, 10_000_000)]);
    let supplies = item(&s, SUPPLIES, 2027);
    let message = refused(&mut s, |s| pay(s, "2027-03-10", "1", &[(supplies, 1)]));
    assert!(message.contains("opening balances first"), "{message}");
    s.open("2027-02-01", 0, [0, 0]);

    for (date, expected) in [
        ("2027-01-31", "start on 2027-02-01"),
        ("2028-02-29", "in the future"),
    ] {
        let message = refused(&mut s, |s| pay(s, date, "1", &[(supplies, 1)]));
        assert!(message.contains(expected), "{message}");
    }
    let message = refused(&mut s, |s| pay(s, "2027-03-10", "1", &[(999, 1)]));
    assert!(message.contains("budget item"), "{message}");

    let bank = s.banks[0];
    set_bank_account_active(&mut s.db, &s.treasurer, bank, false, s.now).unwrap();
    let message = refused(&mut s, |s| pay(s, "2027-03-10", "1", &[(supplies, 1)]));
    assert!(message.contains("bank account is not active"), "{message}");
    set_bank_account_active(&mut s.db, &s.treasurer, bank, true, s.now).unwrap();

    let admin = s.admin;
    let new = details(&s, "2027-03-10", "1", &[(supplies, 1)]);
    let message = refused(&mut s, |s| post_voucher(&mut s.db, &admin, &new, s.now));
    assert!(message.contains("role does not allow"), "{message}");
    let id = post(&mut s, &new).unwrap();
    let message = refused(&mut s, |s| {
        cancel_voucher(&mut s.db, &admin, id, "x", s.now)
    });
    assert!(message.contains("role does not allow"), "{message}");

    // The voucher now fixes the bank account and the start month.
    let used: Vec<bool> = list_bank_accounts(s.db.connection())
        .unwrap()
        .iter()
        .map(|account| account.is_used)
        .collect();
    assert_eq!(used, [true, false]);
    let error = s.try_open("2027-04-01", 0, [0, 0]).unwrap_err();
    assert!(
        matches!(&error, StorageError::StartMonthRefused { reason } if reason.contains("voucher")),
        "{error}"
    );
}

#[test]
fn a_closed_month_refuses_vouchers_and_cancelling() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    let id = pay(&mut s, "2027-01-15", "1001", &[(supplies, 100)]).unwrap();
    s.close("2027-01-01");
    let message = refused(&mut s, |s| pay(s, "2027-01-20", "1002", &[(supplies, 1)]));
    assert!(message.contains("month is closed"), "{message}");
    let message = refused(&mut s, |s| cancel(s, id));
    assert!(message.contains("month is closed"), "{message}");

    s.sqlite_refuses(
        "UPDATE checks SET status = 'cancelled', status_reason = 'x', status_at = 'x', \
         status_by_user_id = 1",
        "the month is closed",
    );
    s.sqlite_refuses(
        &copy_voucher("number = 'X', serial = 2"),
        "the month is closed",
    );
    pay(&mut s, "2027-02-01", "1002", &[(supplies, 1)]).unwrap();
}

#[test]
fn a_supplier_is_copied_so_editing_it_never_changes_a_voucher() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    let mut supplier = SupplierDetails {
        name: "Synthetic Store".into(),
        address: "Poblacion".into(),
        tin: "111-222-333".into(),
        contact_number: String::new(),
    };
    let supplier_id = create_supplier(&mut s.db, &s.treasurer, &supplier, s.now).unwrap();
    let mut new = details(&s, "2027-03-10", "1001", &[(supplies, 100)]);
    new.payee = PayeeDetails::Supplier(supplier_id);
    let id = post(&mut s, &new).unwrap();

    supplier.name = "Renamed Store".into();
    update_supplier(&mut s.db, &s.treasurer, supplier_id, &supplier, s.now).unwrap();
    let payee: String =
        s.db.connection()
            .query_row(
                "SELECT payee_name || '|' || payee_address || '|' || payee_tin FROM vouchers \
             WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(payee, "Synthetic Store|Poblacion|111-222-333");

    set_supplier_active(&mut s.db, &s.treasurer, supplier_id, false, s.now).unwrap();
    new.check_number = "1002".into();
    let message = refused(&mut s, |s| post(s, &new));
    assert!(message.contains("supplier is not active"), "{message}");
}

const OBLIGATED: &str = "than disbursement vouchers already obligate";

fn cancel_budget_sql(id: i64) -> String {
    format!(
        "UPDATE budget_entries SET status = 'cancelled', status_reason = 'x', status_at = 'x', \
         status_by_user_id = 1 WHERE id = {id}"
    )
}

#[test]
fn no_item_is_over_obligated_on_any_date() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    // 100,000.00, then 150,000.00 from June, then 120,000.00 from September.
    let june = budget(
        &mut s,
        2027,
        "2027-06-01",
        Some(FundingSource::NewRevenue),
        &[(SUPPLIES, 5_000_000)],
    );
    let left = |s: &Setup, date: &str| available(s.db.connection(), supplies, date).unwrap();
    let message = refused(&mut s, |s| {
        pay(s, "2027-05-31", "1", &[(supplies, 10_000_001)])
    });
    assert!(message.contains("only ₱100,000.00 left"), "{message}");
    pay(&mut s, "2027-07-01", "1", &[(supplies, 11_000_000)]).unwrap();
    // A late entry for May must leave enough for July.
    assert_eq!(left(&s, "2027-05-01"), Money::from_centavos(4_000_000));
    refused(&mut s, |s| {
        pay(s, "2027-05-01", "2", &[(supplies, 4_000_001)])
    });

    // From the budget side: neither a reduction nor a cancellation can take
    // what is obligated. The app says why, and SQLite itself refuses too.
    let reduce = draft(
        &mut s,
        2027,
        "2027-09-01",
        Some(FundingSource::Savings),
        &[(SUPPLIES, -4_000_001), (HONORARIA, 4_000_001)],
    );
    let message = refused(&mut s, |s| {
        post_budget(&mut s.db, &s.treasurer, reduce, s.now)
    });
    assert!(message.contains(OBLIGATED), "{message}");
    let message = refused(&mut s, |s| {
        cancel_budget(&mut s.db, &s.treasurer, june, "x", s.now)
    });
    assert!(message.contains(OBLIGATED), "{message}");
    s.sqlite_refuses(
        &format!(
            "UPDATE budget_entries SET status = 'posted', posted_at = 'x', \
             posted_by_user_id = 1 WHERE id = {reduce}"
        ),
        "more is obligated than would be appropriated",
    );
    s.sqlite_refuses(
        &cancel_budget_sql(june),
        "more is obligated than would be appropriated",
    );
    assert_eq!(left(&s, "2027-05-01"), Money::from_centavos(4_000_000));

    let line = s.count("SELECT max(id) - 1 FROM budget_entry_lines");
    let smaller = |centavos: i64, line: i64| {
        format!("UPDATE budget_entry_lines SET amount_centavos = {centavos} WHERE id = {line}")
    };
    for sql in [smaller(-3_000_000, line), smaller(3_000_000, line + 1)] {
        s.db.connection().execute(&sql, []).unwrap();
    }
    post_budget(&mut s.db, &s.treasurer, reduce, s.now).unwrap();
    assert_eq!(left(&s, "2027-05-01"), Money::from_centavos(1_000_000));
    refused(&mut s, |s| {
        pay(s, "2027-08-01", "3", &[(supplies, 1_000_001)])
    });
    pay(&mut s, "2027-08-01", "3", &[(supplies, 1_000_000)]).unwrap();
    assert_eq!(left(&s, "2027-12-31"), Money::ZERO);
}

#[test]
fn only_a_continuing_item_is_charged_in_a_later_year() {
    let mut s = ready();
    let (buildings, supplies) = (item(&s, BUILDINGS, 2027), item(&s, SUPPLIES, 2027));
    let pay_2028 =
        |s: &mut Setup, check: &str, item: i64| pay(s, "2028-01-10", check, &[(item, 15_000_000)]);
    let message = refused(&mut s, |s| pay_2028(s, "1", buildings));
    assert!(message.contains("lapsed"), "{message}");
    set_continuing(&mut s.db, &s.treasurer, buildings, true).unwrap();
    pay_2028(&mut s, "1", buildings).unwrap();
    let message = refused(&mut s, |s| pay_2028(s, "2", buildings));
    assert!(
        message.contains("Buildings and Other Structures (DF), 2027 has only ₱50,000.00"),
        "{message}"
    );
    let message = refused(&mut s, |s| {
        set_continuing(&mut s.db, &s.treasurer, buildings, false)
    });
    assert!(
        message.contains("voucher of a later year is charged"),
        "{message}"
    );
    s.sqlite_refuses(
        &format!("UPDATE appropriations SET is_continuing = 0 WHERE id = {buildings}"),
        "later year",
    );

    // An item of a later year is not charged early.
    budget(&mut s, 2028, "2027-10-15", None, &[(SUPPLIES, 100)]);
    let next = item(&s, SUPPLIES, 2028);
    let message = refused(&mut s, |s| pay(s, "2027-12-31", "2", &[(next, 1)]));
    assert!(message.contains("later year's budget"), "{message}");
    pay(&mut s, "2027-12-31", "2", &[(supplies, 1)]).unwrap();
}

/// An SQL copy of the first voucher with some columns changed.
fn copy_voucher(changes: &str) -> String {
    const COLUMNS: [&str; 20] = [
        "number",
        "serial",
        "fiscal_year_id",
        "period_id",
        "voucher_date",
        "supplier_id",
        "payee_name",
        "payee_address",
        "payee_tin",
        "particulars",
        "bank_account_id",
        "line_count",
        "total_centavos",
        "barangay_name",
        "municipality",
        "province",
        "treasurer_name",
        "punong_barangay_name",
        "status",
        "created_by_user_id",
    ];
    let values: Vec<&str> = COLUMNS
        .iter()
        .map(|column| {
            changes
                .split(", ")
                .find_map(|change| change.strip_prefix(&format!("{column} = ")))
                .unwrap_or(column)
        })
        .collect();
    format!(
        "INSERT INTO vouchers ({}, created_at) SELECT {}, 'x' FROM vouchers ORDER BY id LIMIT 1",
        COLUMNS.join(", "),
        values.join(", ")
    )
}

#[test]
fn sqlite_itself_protects_vouchers_and_checks() {
    let mut s = ready();
    let (supplies, buildings) = (item(&s, SUPPLIES, 2027), item(&s, BUILDINGS, 2027));
    pay(&mut s, "2027-03-10", "0001001", &[(supplies, 100)]).unwrap();

    for (sql, message) in [
        ("DELETE FROM vouchers", "cannot be deleted"),
        ("DELETE FROM voucher_lines", "cannot be deleted"),
        ("DELETE FROM checks", "cannot be deleted"),
        (
            "UPDATE vouchers SET total_centavos = 1",
            "cannot be changed",
        ),
        ("UPDATE vouchers SET payee_name = 'x'", "cannot be changed"),
        (
            "UPDATE voucher_lines SET amount_centavos = 1",
            "cannot be changed",
        ),
        ("UPDATE checks SET check_number = '2'", "cannot be changed"),
        (
            "UPDATE vouchers SET status = 'cancelled', status_reason = 'x', status_at = 'x', \
             status_by_user_id = 1",
            "still has an issued check",
        ),
        (
            "UPDATE bank_accounts SET account_number = '9' WHERE id = 1",
            "is used",
        ),
        (
            "UPDATE opening_balances SET start_date = '2027-04-01'",
            "before the start month",
        ),
        (
            "UPDATE budget_entries SET status = 'cancelled', status_reason = 'x', \
             status_at = 'x', status_by_user_id = 1",
            "vouchers use the annual budget",
        ),
        (
            "INSERT INTO voucher_lines (voucher_id, line_number, appropriation_id, \
             amount_centavos) VALUES (1, 2, 1, 1)",
            "does not fit the voucher",
        ),
        (
            "INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
             created_by_user_id, created_at) VALUES (1, 1, '2', 'issued', 1, 'x')",
            "the voucher has a check",
        ),
    ] {
        s.sqlite_refuses(sql, message);
    }
    for (changes, message) in [
        ("serial = 2", "its number exists"),
        ("number = 'X'", "its number exists"),
        (
            "number = 'X', serial = 2, voucher_date = '2027-04-01'",
            "not dated in its month",
        ),
        (
            "number = 'X', serial = 2, voucher_date = '2026-12-31'",
            "before the start month",
        ),
    ] {
        s.sqlite_refuses(&copy_voucher(changes), message);
    }

    // REPLACE removes rows without firing the delete triggers.
    for (table, message) in [
        ("vouchers", "its number exists"),
        ("voucher_lines", "the voucher line exists"),
        ("checks", "the number is used"),
    ] {
        let sql = format!("INSERT OR REPLACE INTO {table} SELECT * FROM {table}");
        s.sqlite_refuses(&sql, message);
    }

    // A second voucher, line by line: the lines must fit and be covered.
    let two = "number = 'X', serial = 2, line_count = 2, total_centavos = 10000100";
    s.db.connection().execute(&copy_voucher(two), []).unwrap();
    let id = s.count("SELECT max(id) FROM vouchers");
    let line = |number: i64, item: i64, centavos: i64| {
        format!(
            "INSERT INTO voucher_lines (voucher_id, line_number, appropriation_id, \
             amount_centavos) VALUES ({id}, {number}, {item}, {centavos})"
        )
    };
    // 100,000.00 less 1.00 is left of the supplies.
    s.sqlite_refuses(&line(1, supplies, 9_999_901), "than is appropriated");
    s.sqlite_refuses(&line(1, supplies, 10_000_100), "does not fit");
    s.db.connection()
        .execute(&line(1, supplies, 9_999_900), [])
        .unwrap();
    s.sqlite_refuses(&line(2, buildings, 201), "does not fit");
    s.sqlite_refuses(&line(2, buildings, 199), "does not fit");
    s.db.connection()
        .execute(&line(2, buildings, 200), [])
        .unwrap();
    s.sqlite_refuses(
        &format!(
            "INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
             created_by_user_id, created_at) VALUES ({id}, 1, '1001', 'issued', 1, 'x')"
        ),
        "the number is used",
    );
    s.sqlite_refuses(
        &format!(
            "INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
             created_by_user_id, created_at) VALUES ({id}, 2, '2', 'issued', 1, 'x')"
        ),
        "does not match a posted voucher",
    );
    for number in ["12A", "000", ""] {
        s.sqlite_refuses(
            &format!(
                "INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
                 created_by_user_id, created_at) VALUES ({id}, 1, '{number}', 'issued', 1, 'x')"
            ),
            "CHECK",
        );
    }
}

#[test]
fn an_annual_budget_in_use_is_cancelled_only_with_a_draft_that_covers_it() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    pay(&mut s, "2027-03-10", "1001", &[(supplies, 7_000_000)]).unwrap();
    let annual = s.count("SELECT id FROM budget_entries");
    let year = s.count("SELECT id FROM fiscal_years WHERE year = 2027");
    let message = refused(&mut s, |s| {
        cancel_budget(&mut s.db, &s.treasurer, annual, "x", s.now)
    });
    assert!(message.contains("vouchers are charged to it"), "{message}");

    // The service for this comes in part 3 (M6-08). SQLite already allows it
    // only when a draft covers everything obligated.
    let c = s.db.connection();
    c.execute(
        "INSERT INTO budget_entries (fiscal_year_id, kind, ordinance_number, ordinance_date, \
         status, created_by_user_id, created_at) \
         VALUES (?1, 'annual', 'New', '2027-04-01', 'draft', 1, 'x')",
        [year],
    )
    .unwrap();
    let new = c.last_insert_rowid();
    c.execute(
        "INSERT INTO budget_entry_lines (entry_id, fund_id, account_id, expense_class, \
         amount_centavos) SELECT ?1, fund_id, account_id, expense_class, 6999999 \
         FROM appropriations WHERE id = ?2",
        [new, supplies],
    )
    .unwrap();
    let cancel = cancel_budget_sql(annual);
    s.sqlite_refuses(&cancel, "vouchers use the annual budget");
    c.execute(
        "UPDATE budget_entry_lines SET amount_centavos = 7000000 WHERE entry_id = ?1",
        [new],
    )
    .unwrap();
    c.execute(&cancel, []).unwrap();
    c.execute(
        "UPDATE budget_entries SET status = 'posted', posted_at = 'x', posted_by_user_id = 1 \
         WHERE id = ?1",
        [new],
    )
    .unwrap();
    let left = available(c, supplies, "2027-03-10").unwrap();
    assert_eq!(left, Money::ZERO);
}

/// A small repeatable random sequence (xorshift).
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        i64::try_from(self.0 % limit).unwrap()
    }
}

#[test]
fn random_vouchers_agree_with_a_second_calculation_and_with_sqlite() {
    let mut s = ready();
    budget(
        &mut s,
        2027,
        "2027-06-15",
        Some(FundingSource::Savings),
        &[(SUPPLIES, -3_000_000), (HONORARIA, 3_000_000)],
    );
    budget(
        &mut s,
        2027,
        "2027-09-15",
        Some(FundingSource::NewRevenue),
        &[(SUPPLIES, 6_000_000)],
    );
    let supplies = item(&s, SUPPLIES, 2027);
    let appropriated = |day: &str| match day {
        d if d < "2027-06-15" => 10_000_000,
        d if d < "2027-09-15" => 7_000_000,
        _ => 13_000_000,
    };
    let mut posted: Vec<(i64, String, i64)> = Vec::new();
    let mut random = Random(0x5EED_2027);
    let (mut accepted, mut too_much) = (0, 0);
    for n in 1..=250 {
        if !posted.is_empty() && random.below(4) == 0 {
            let index = usize::try_from(random.below(posted.len() as u64)).unwrap();
            let (id, ..) = posted.remove(index);
            cancel(&mut s, id).unwrap();
            continue;
        }
        let day = format!(
            "2027-{:02}-{:02}",
            random.below(12) + 1,
            random.below(28) + 1
        );
        let centavos = random.below(3_000_000) + 1;
        // Every day of the year is tried, not only the ones that matter.
        let fits = (1..=12)
            .flat_map(|month| (1..=31).map(move |d| format!("2027-{month:02}-{d:02}")))
            .filter(|d| *d >= day)
            .all(|d| {
                let obligated: i64 = posted
                    .iter()
                    .filter(|(_, date, _)| *date <= d)
                    .map(|(.., amount)| amount)
                    .sum();
                obligated + centavos <= appropriated(&d)
            });
        let result = pay(&mut s, &day, &n.to_string(), &[(supplies, centavos)]);
        assert_eq!(result.is_ok(), fits, "{day} {centavos}: {result:?}");
        if let Ok(id) = result {
            accepted += 1;
            posted.push((id, day, centavos));
            continue;
        }
        too_much += 1;
        // With the app bypassed, SQLite refuses the same line.
        let c = s.db.connection();
        c.execute_batch("SAVEPOINT bypass").unwrap();
        let period = format!(
            "(SELECT id FROM accounting_periods WHERE '{day}' BETWEEN start_date AND end_date)"
        );
        c.execute(
            &format!(
                "INSERT INTO vouchers (number, serial, fiscal_year_id, period_id, voucher_date, \
                 payee_name, payee_address, payee_tin, particulars, bank_account_id, line_count, \
                 total_centavos, barangay_name, municipality, province, treasurer_name, \
                 punong_barangay_name, status, created_by_user_id, created_at) \
                 SELECT 'X', 9999, fiscal_year_id, id, '{day}', 'x', '', '', 'x', 1, 1, \
                 {centavos}, 'x', '', '', 'x', '', 'posted', 1, 'x' \
                 FROM accounting_periods WHERE id = {period}"
            ),
            [],
        )
        .unwrap();
        s.sqlite_refuses(
            &format!(
                "INSERT INTO voucher_lines (voucher_id, line_number, appropriation_id, \
                 amount_centavos) VALUES (last_insert_rowid(), 1, {supplies}, {centavos})"
            ),
            "more would be obligated than is appropriated",
        );
        c.execute_batch("ROLLBACK TO bypass; RELEASE bypass")
            .unwrap();
    }
    assert!(accepted > 20 && too_much > 20, "{accepted} {too_much}");
    let total: i64 = posted.iter().map(|(.., amount)| amount).sum();
    assert_eq!(
        s.count(
            "SELECT sum(l.amount_centavos) FROM voucher_lines l JOIN vouchers v \
             ON v.id = l.voucher_id WHERE v.status = 'posted'"
        ),
        total
    );
    assert_eq!(
        s.count(
            "SELECT count(*) FROM checks c JOIN vouchers v ON v.id = c.voucher_id \
             WHERE (c.status = 'issued') <> (v.status = 'posted')"
        ),
        0
    );
    assert!(s.chain_is_intact());
}

#[test]
fn sqlite_allows_a_new_check_only_after_the_spoiled_one_is_cancelled() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    let id = pay(&mut s, "2027-03-10", "1001", &[(supplies, 100)]).unwrap();
    let new_check = |number: &str| {
        format!(
            "INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
             created_by_user_id, created_at) VALUES ({id}, 1, '{number}', 'issued', 1, 'x')"
        )
    };
    s.sqlite_refuses(&new_check("1002"), "the voucher has a check");
    let replace = new_check("1002").replace("INSERT", "INSERT OR REPLACE");
    s.sqlite_refuses(&replace, "the voucher has a check");
    let c = s.db.connection();
    let cancel = "UPDATE checks SET status = 'cancelled', status_reason = 'Spoiled', \
                  status_at = 'x', status_by_user_id = 1 WHERE check_number = '1001'";
    c.execute(cancel, []).unwrap();
    s.sqlite_refuses(cancel, "cannot be changed");
    s.sqlite_refuses(&new_check("01001"), "the number is used");
    let replace = new_check("01001").replace("INSERT", "INSERT OR REPLACE");
    s.sqlite_refuses(&replace, "the number is used");
    c.execute(&new_check("1002"), []).unwrap();
    assert_eq!(s.count("SELECT count(*) FROM checks"), 2);

    // Cancelling the voucher cancels the check it has now.
    cancel_voucher(&mut s.db, &s.treasurer, id, "Wrong payee", s.now).unwrap();
    assert_eq!(
        s.count("SELECT count(*) FROM checks WHERE status = 'issued'"),
        0
    );
    s.sqlite_refuses(&new_check("1003"), "does not match a posted voucher");
}

fn register(s: &Setup, filter: CheckFilter) -> CheckRegister {
    list_checks(s.db.connection(), filter, 1).unwrap()
}

/// The check numbers listed, each with `x` if it is cancelled.
fn numbers(register: &CheckRegister) -> Vec<String> {
    let mark = |reason: &Option<String>| if reason.is_some() { "x" } else { "" };
    register
        .checks
        .iter()
        .map(|check| format!("{}{}", check.number, mark(&check.reason)))
        .collect()
}

#[test]
fn a_spoiled_check_is_replaced_and_its_number_stays_used() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    let id = pay(&mut s, "2027-03-10", "1001", &[(supplies, 100)]).unwrap();
    let bank = s.totals(Book::Bank(s.banks[0]), "2027-03-01");
    let replace = |s: &mut Setup, number: &str, reason: &str| {
        replace_check(&mut s.db, &s.treasurer, id, number, reason, s.now)
    };
    for (number, reason, expected) in [
        ("01001", "Torn", "already used by voucher 2027-03-0001"),
        ("12A", "Torn", "check number"),
        ("1002", " ", "required"),
    ] {
        let message = refused(&mut s, |s| replace(s, number, reason));
        assert!(message.contains(expected), "{message}");
    }
    let admin = s.admin;
    let message = refused(&mut s, |s| {
        replace_check(&mut s.db, &admin, id, "1002", "Torn", s.now)
    });
    assert!(message.contains("role does not allow"), "{message}");

    replace(&mut s, "1002", "Torn").unwrap();
    let (action, values) = s.last_audit();
    assert_eq!(action, "checks.replace");
    for part in ["1001", "1002", "Torn", "2027-03-0001"] {
        assert!(values.contains(part), "{part}: {values}");
    }
    // The same date, payee and amount. The bank book pays it once.
    let checks = checks_of(s.db.connection(), id).unwrap();
    assert_eq!(checks.len(), 2);
    let [old, new] = [&checks[0], &checks[1]];
    assert_eq!(
        (&old.date, &old.payee, old.amount),
        (&new.date, &new.payee, new.amount)
    );
    assert_eq!(
        (old.reason.as_deref(), new.reason.as_deref()),
        (Some("Torn"), None)
    );
    assert_eq!(s.totals(Book::Bank(s.banks[0]), "2027-03-01"), bank);
    let all = register(&s, CheckFilter::default());
    assert_eq!(numbers(&all), ["1002", "1001x"]);
    assert_eq!(all.issued_total, Money::from_centavos(100));

    // Cancelled numbers stay used, for a replacement too.
    let message = refused(&mut s, |s| replace(s, "1001", "Torn"));
    assert!(message.contains("already used"), "{message}");
    cancel(&mut s, id).unwrap();
    let message = refused(&mut s, |s| replace(s, "1003", "Torn"));
    assert!(message.contains("voucher is cancelled"), "{message}");
    let id = pay(&mut s, "2027-01-10", "1004", &[(supplies, 100)]).unwrap();
    s.close("2027-01-01");
    let message = refused(&mut s, |s| {
        replace_check(&mut s.db, &s.treasurer, id, "1005", "Torn", s.now)
    });
    assert!(message.contains("month is closed"), "{message}");
    assert!(s.chain_is_intact());
}

fn statement(s: &Setup, year: i32, month: u32) -> Saob {
    let year = s.count(&format!("SELECT id FROM fiscal_years WHERE year = {year}"));
    get_saob(s.db.connection(), year, month).unwrap()
}

/// Each item of a part: its account, then total, obligations and balance.
fn rows(part: &SaobPart) -> Vec<(String, [i64; 3])> {
    part.classes
        .iter()
        .flat_map(|class| &class.lines)
        .map(|line| {
            let a = &line.amounts;
            let amounts = [a.total, a.obligations, a.balance].map(Money::centavos);
            (line.account[..8].to_owned(), amounts)
        })
        .collect()
}

#[test]
fn the_books_match_the_example_in_the_plan() {
    let mut s = setup();
    s.open("2027-03-01", 0, [16_757_985, 0]);
    budget(
        &mut s,
        2027,
        "2026-10-15",
        None,
        &[(HONORARIA, 58_000_000), (SUPPLIES, 17_000_000)],
    );
    let (honoraria, supplies) = (item(&s, HONORARIA, 2027), item(&s, SUPPLIES, 2027));
    pay(&mut s, "2027-03-05", "1001", &[(supplies, 2_500_050)]).unwrap();
    let second = pay(&mut s, "2027-03-08", "1002", &[(supplies, 1_200_000)]).unwrap();
    cancel(&mut s, second).unwrap();
    let lines = [(honoraria, 4_000_000), (supplies, 500_000)];
    pay(&mut s, "2027-03-12", "1003", &lines).unwrap();

    let book = s.book(Book::Bank(s.banks[0]), "2027-03-01").page;
    let entries: Vec<_> = book
        .lines
        .iter()
        .map(|row| {
            (
                row.entry.particulars.as_str(),
                row.entry.reference.as_str(),
                row.balance.centavos(),
            )
        })
        .collect();
    assert_eq!(
        entries,
        [
            ("Juan Synthetic, 2027-03-0001", "Check 1001", 14_257_935),
            ("Juan Synthetic, 2027-03-0003", "Check 1003", 9_757_935),
        ]
    );
    assert_eq!(
        s.totals(Book::Bank(s.banks[0]), "2027-03-01"),
        [16_757_985, 0, 7_000_050, 9_757_935]
    );
    let saob = statement(&s, 2027, 3);
    assert_eq!(
        rows(&saob.current),
        [
            ("5-01-010".into(), [58_000_000, 4_000_000, 54_000_000]),
            ("5-02-030".into(), [17_000_000, 3_000_050, 13_999_950]),
        ]
    );
    let total = saob.total;
    assert_eq!(
        [total.total, total.obligations, total.balance].map(Money::centavos),
        [75_000_000, 7_000_050, 67_999_950]
    );
    // Before the vouchers' month, nothing is obligated.
    assert_eq!(statement(&s, 2027, 2).total.obligations, Money::ZERO);

    let all = register(&s, CheckFilter::default());
    assert_eq!(numbers(&all), ["1003", "1002x", "1001"]);
    assert_eq!((all.issued, all.cancelled), (2, 1));
    assert_eq!(all.issued_total, Money::from_centavos(7_000_050));
}

#[test]
fn a_continuing_item_stays_in_the_statement_for_the_year_it_is_used_up() {
    let mut s = ready();
    let buildings = item(&s, BUILDINGS, 2027);
    set_continuing(&mut s.db, &s.treasurer, buildings, true).unwrap();
    pay(&mut s, "2027-11-05", "1", &[(buildings, 5_000_000)]).unwrap();
    let year = s.count("SELECT id FROM fiscal_years WHERE year = 2028");
    let carried = |s: &Setup| {
        continuing_items(s.db.connection(), year)
            .unwrap()
            .iter()
            .map(|item| item.item.amount.centavos())
            .collect::<Vec<_>>()
    };
    let offered = |s: &Setup, date: &str| {
        chargeable_items(s.db.connection(), date)
            .unwrap()
            .into_iter()
            .map(|item| (item.label, item.available.centavos()))
            .collect::<Vec<_>>()
    };
    let label = "5-04-010 Buildings and Other Structures (DF)";
    assert_eq!(carried(&s), [15_000_000]);
    assert_eq!(
        offered(&s, "2028-02-10"),
        [(format!("{label}, 2027"), 15_000_000)]
    );
    assert_eq!(offered(&s, "2027-02-10").len(), 3);
    assert_eq!(
        rows(&statement(&s, 2028, 1).continuing),
        [("5-04-010".into(), [20_000_000, 5_000_000, 15_000_000])]
    );

    // Used up in February: not offered again, but listed to the year's end.
    pay(&mut s, "2028-02-10", "2", &[(buildings, 15_000_000)]).unwrap();
    assert_eq!(carried(&s), [15_000_000], "what the year began with");
    assert_eq!(offered(&s, "2028-02-10"), []);
    assert_eq!(
        rows(&statement(&s, 2028, 1).continuing),
        [("5-04-010".into(), [20_000_000, 5_000_000, 15_000_000])]
    );
    for month in [2, 12] {
        assert_eq!(
            rows(&statement(&s, 2028, month).continuing),
            [("5-04-010".into(), [20_000_000, 20_000_000, 0])]
        );
    }
    // The year it was appropriated in still shows its own obligations only.
    assert_eq!(
        rows(&statement(&s, 2027, 12).current)[2],
        ("5-04-010".into(), [20_000_000, 5_000_000, 15_000_000])
    );
}

#[test]
fn a_check_above_the_bank_balance_is_allowed_and_the_balance_is_shown() {
    let mut s = ready();
    let honoraria = item(&s, HONORARIA, 2027);
    let bank = s.banks[0];
    let balance = |s: &Setup, date: &str| {
        let new = details(s, date, "9", &[(honoraria, 1)]);
        let preview = preview_voucher(s.db.connection(), &new, s.now).unwrap();
        preview.bank_balance.centavos()
    };
    assert_eq!(balance(&s, "2027-01-01"), 10_000_000);
    s.credit("2027-03-10", bank, "CM-1", 500_000);
    pay(&mut s, "2027-05-10", "1", &[(honoraria, 2_000_000)]).unwrap();
    // A later check counts, and a later credit does not.
    assert_eq!(balance(&s, "2027-03-09"), 8_500_000);
    assert_eq!(balance(&s, "2027-05-10"), 8_500_000);
    s.credit("2027-06-10", bank, "CM-2", 1_000_000);
    assert_eq!(balance(&s, "2027-06-09"), 8_500_000);
    assert_eq!(balance(&s, "2027-06-10"), 9_500_000);

    pay(&mut s, "2027-07-01", "2", &[(honoraria, 12_000_000)]).unwrap();
    assert_eq!(balance(&s, "2027-07-02"), -2_500_000);
    let totals = s.totals(Book::Bank(bank), "2027-07-01");
    assert_eq!(totals, [9_500_000, 0, 12_000_000, -2_500_000]);
}

#[test]
fn a_closed_month_keeps_its_bank_total_with_the_checks_in_it() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    pay(&mut s, "2027-01-15", "1001", &[(supplies, 250_000)]).unwrap();
    let before = s.totals(Book::Bank(s.banks[0]), "2027-01-01");
    assert_eq!(before, [10_000_000, 0, 250_000, 9_750_000]);
    s.close("2027-01-01");
    assert_eq!(s.totals(Book::Bank(s.banks[0]), "2027-01-01"), before);
    assert_eq!(s.totals(Book::Bank(s.banks[0]), "2027-02-01")[0], 9_750_000);
}

#[test]
fn vouchers_and_checks_are_searched_filtered_and_paged() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    for n in 1..=u64::from(VOUCHER_PAGE_SIZE) + 1 {
        let month = if n == 1 { "01" } else { "02" };
        let date = format!("2027-{month}-15");
        pay(&mut s, &date, &format!("70{n:02}"), &[(supplies, 100)]).unwrap();
    }
    let mut other = details(&s, "2027-02-20", "7001", &[(supplies, 5)]);
    other.bank_account_id = s.banks[1];
    other.particulars = "100% done_".into();
    let last = post(&mut s, &other).unwrap();

    let search = |s: &Setup, query: &str, page: u32| {
        let page = list_vouchers(s.db.connection(), query, page).unwrap();
        (page.vouchers.len(), page.page, page.pages, page.total)
    };
    assert_eq!(search(&s, "", 1), (50, 1, 2, 52));
    assert_eq!(search(&s, "", 99), (2, 2, 2, 52));
    assert_eq!(search(&s, " JUAN ", 1).3, 52);
    assert_eq!(search(&s, "7001", 1).3, 2);
    assert_eq!(search(&s, "2027-01-0001", 1).3, 1);
    assert_eq!(search(&s, "0% done_", 1).3, 1);
    assert_eq!(search(&s, "%", 1).3, 1, "a sign is only a sign");
    assert_eq!(search(&s, "nobody", 1), (0, 1, 1, 0));
    let page = list_vouchers(s.db.connection(), "", 1).unwrap();
    assert_eq!(page.vouchers[0].id, last, "newest first");

    let (voucher, lines) = get_voucher(s.db.connection(), last).unwrap();
    assert_eq!(voucher.account, "Synthetic Bank 00-2");
    assert!(voucher.is_open);
    assert_eq!(
        lines,
        [(
            "5-02-030 Office Supplies Expenses (GF)".to_owned(),
            Money::from_centavos(5)
        )]
    );
    assert!(get_voucher(s.db.connection(), 999).is_err());

    let first = list_checks(s.db.connection(), CheckFilter::default(), 1).unwrap();
    assert_eq!(first.checks.len(), CHECK_PAGE_SIZE as usize);
    assert_eq!((first.pages, first.issued), (2, 52));
    assert_eq!(first.issued_total, Money::from_centavos(5_105));
    let january = CheckFilter {
        bank_account_id: Some(s.banks[0]),
        period_id: Some(s.period("2027-01-01")),
    };
    assert_eq!(numbers(&register(&s, january)), ["7001"]);
    let other = CheckFilter {
        bank_account_id: Some(s.banks[1]),
        period_id: None,
    };
    assert_eq!(register(&s, other).issued_total, Money::from_centavos(5));
}

#[test]
fn a_random_year_agrees_across_budget_statement_register_and_bank() {
    let mut s = ready();
    let items = [HONORARIA, SUPPLIES, BUILDINGS].map(|which| item(&s, which, 2027));
    let mut random = Random(0xBA5E_2027);
    let mut check = 0;
    // Voucher id, month, bank account, and what it charges each item.
    let mut posted: Vec<(i64, usize, usize, [i64; 3])> = Vec::new();
    let mut used = 0;
    let mut moved = [0_i64; 12];
    for step in 0..160 {
        let month = usize::try_from(random.below(12)).unwrap();
        match random.below(10) {
            0 if !posted.is_empty() => {
                let index = usize::try_from(random.below(posted.len() as u64)).unwrap();
                cancel(&mut s, posted.remove(index).0).unwrap();
            }
            1 if !posted.is_empty() => {
                let index = usize::try_from(random.below(posted.len() as u64)).unwrap();
                check += 1;
                used += 1;
                let number = check.to_string();
                let id = posted[index].0;
                replace_check(&mut s.db, &s.treasurer, id, &number, "Torn", s.now).unwrap();
            }
            2 if step % 3 == 0 => {
                // Savings moved from the supplies to the honoraria.
                let centavos = random.below(400_000) + 1;
                let date = format!("2027-{:02}-01", month + 1);
                let moves = [(SUPPLIES, -centavos), (HONORARIA, centavos)];
                let id = draft(&mut s, 2027, &date, Some(FundingSource::Savings), &moves);
                if post_budget(&mut s.db, &s.treasurer, id, s.now).is_ok() {
                    moved[month] += centavos;
                } else {
                    discard_draft(&mut s.db, &s.treasurer, id).unwrap();
                }
            }
            _ => {
                let mut charged = [0; 3];
                for amount in &mut charged {
                    *amount = random.below(900_000);
                }
                charged[usize::try_from(random.below(3)).unwrap()] += 1;
                let lines: Vec<(i64, i64)> = items
                    .iter()
                    .copied()
                    .zip(charged)
                    .filter(|(_, centavos)| *centavos > 0)
                    .collect();
                check += 1;
                let date = format!("2027-{:02}-{:02}", month + 1, random.below(28) + 1);
                let bank = usize::try_from(random.below(2)).unwrap();
                let mut new = details(&s, &date, &check.to_string(), &lines);
                new.bank_account_id = s.banks[bank];
                if let Ok(id) = post(&mut s, &new) {
                    used += 1;
                    posted.push((id, month, bank, charged));
                }
            }
        }
    }
    assert!(posted.len() > 30, "{}", posted.len());

    // The second calculation, month by month, from the list above only.
    let appropriated = [60_000_000, 10_000_000, 20_000_000];
    let mut bank_before = [10_000_000, 0];
    for month in 0..12 {
        let number = u32::try_from(month + 1).unwrap();
        let start = format!("2027-{number:02}-01");
        let moved: i64 = moved[..=month].iter().sum();
        let mut expected = Vec::new();
        for (n, account) in ["5-01-010", "5-02-030", "5-04-010"].into_iter().enumerate() {
            let total = appropriated[n] + [moved, -moved, 0][n];
            let obligated: i64 = posted
                .iter()
                .filter(|(_, m, ..)| *m <= month)
                .map(|(.., charged)| charged[n])
                .sum();
            assert!(obligated <= total);
            expected.push((account.to_owned(), [total, obligated, total - obligated]));
        }
        let saob = statement(&s, 2027, number);
        assert_eq!(rows(&saob.current), expected, "{start}");
        for (bank, before) in bank_before.iter_mut().enumerate() {
            let paid: i64 = posted
                .iter()
                .filter(|(_, m, b, _)| (*m, *b) == (month, bank))
                .map(|(.., charged)| charged.iter().sum::<i64>())
                .sum();
            let closing = *before - paid;
            assert_eq!(
                s.totals(Book::Bank(s.banks[bank]), &start),
                [*before, 0, paid, closing],
                "{start}"
            );
            *before = closing;
            let filter = CheckFilter {
                bank_account_id: Some(s.banks[bank]),
                period_id: Some(s.period(&start)),
            };
            assert_eq!(register(&s, filter).issued_total.centavos(), paid);
        }
    }
    let all = register(&s, CheckFilter::default());
    assert_eq!(all.issued as usize, posted.len());
    assert_eq!(
        all.issued + all.cancelled,
        used,
        "every number used is kept"
    );
    assert_eq!(
        all.issued_total,
        statement(&s, 2027, 12).total.obligations,
        "checks issued are the obligations"
    );
    assert!(s.chain_is_intact());
}

#[test]
fn a_year_of_two_thousand_vouchers_opens_quickly() {
    let mut s = ready();
    let honoraria = item(&s, HONORARIA, 2027);
    pay(&mut s, "2027-12-01", "1", &[(honoraria, 100)]).unwrap();
    // Copies of the first voucher, written in one transaction because posting
    // 2,000 one at a time only makes the test slow. The triggers check each.
    let c = s.db.connection();
    c.execute_batch(
        "BEGIN; WITH RECURSIVE n(i) AS (SELECT 2 UNION ALL SELECT i + 1 FROM n WHERE i < 2000) \
         INSERT INTO vouchers (number, serial, fiscal_year_id, period_id, voucher_date, \
         supplier_id, payee_name, payee_address, payee_tin, particulars, bank_account_id, \
         line_count, total_centavos, barangay_name, municipality, province, treasurer_name, \
         punong_barangay_name, status, created_by_user_id, created_at) \
         SELECT 'S' || i, i, v.fiscal_year_id, p.id, p.start_date, supplier_id, payee_name, \
         payee_address, payee_tin, particulars, bank_account_id, line_count, total_centavos, \
         barangay_name, municipality, province, treasurer_name, punong_barangay_name, v.status, \
         created_by_user_id, created_at FROM n JOIN vouchers v ON v.id = 1 \
         JOIN accounting_periods p ON p.fiscal_year_id = v.fiscal_year_id \
             AND p.start_date = printf('2027-%02d-01', i % 12 + 1); \
         INSERT INTO voucher_lines (voucher_id, line_number, appropriation_id, amount_centavos) \
         SELECT v.id, 1, l.appropriation_id, l.amount_centavos \
         FROM vouchers v JOIN voucher_lines l ON l.id = 1 WHERE v.id > 1; \
         INSERT INTO checks (voucher_id, bank_account_id, check_number, status, \
         created_by_user_id, created_at) \
         SELECT id, bank_account_id, id, 'issued', 1, 'x' FROM vouchers WHERE id > 1; COMMIT;",
    )
    .unwrap();
    let quick = |what: &str, open: &dyn Fn()| {
        let started = std::time::Instant::now();
        open();
        let took = started.elapsed();
        assert!(took.as_millis() < 1_000, "{what} took {took:?}");
    };
    quick("the SAOB", &|| {
        let saob = statement(&s, 2027, 12);
        assert_eq!(saob.total.obligations, Money::from_centavos(200_000));
    });
    quick("the bank book", &|| {
        let totals = s.totals(Book::Bank(s.banks[0]), "2027-12-01");
        assert_eq!(totals[3], 9_800_000);
    });
    quick("the register", &|| {
        assert_eq!(register(&s, CheckFilter::default()).issued, 2_000);
    });
    quick("the vouchers", &|| {
        assert_eq!(
            list_vouchers(c, "synthetic", 40).unwrap().vouchers.len(),
            50
        );
    });
    quick("the budget items", &|| {
        assert_eq!(chargeable_items(c, "2027-12-01").unwrap().len(), 3);
    });
}

#[test]
fn a_failure_halfway_leaves_no_voucher_number_or_obligation() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    // The check is written last, after the voucher and its lines.
    s.db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_late BEFORE INSERT ON main.checks \
             BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;",
        )
        .unwrap();
    refused(&mut s, |s| pay(s, "2027-03-10", "1", &[(supplies, 100)]));
    s.db.connection()
        .execute_batch("DROP TRIGGER fail_late")
        .unwrap();
    let id = pay(&mut s, "2027-03-10", "1", &[(supplies, 100)]).unwrap();
    let (voucher, _) = get_voucher(s.db.connection(), id).unwrap();
    assert_eq!(voucher.number, "2027-03-0001");
}

#[test]
fn a_backup_opened_elsewhere_has_the_same_vouchers_and_totals() {
    let mut s = ready();
    let supplies = item(&s, SUPPLIES, 2027);
    let id = pay(&mut s, "2027-03-10", "1", &[(supplies, 100)]).unwrap();
    replace_check(&mut s.db, &s.treasurer, id, "2", "Torn", s.now).unwrap();
    let password = "synthetic backup password";
    let folder = tempfile::TempDir::new().unwrap();
    let file = create_backup(
        &mut s.db,
        &s.treasurer,
        folder.path(),
        password,
        HashCost::FAST_FOR_TESTS,
        s.now,
    )
    .unwrap();
    let bytes = std::fs::read(file).unwrap();
    let key = BackupHeader::parse(&bytes).unwrap().key(password).unwrap();
    let path = folder.path().join(DATABASE_FILE_NAME);
    std::fs::write(&path, &bytes[BACKUP_HEADER_BYTES..]).unwrap();
    let copy = Database::open_or_create(&path, &MemoryKeyProvider::with_key(key))
        .unwrap()
        .database;

    let (old, new) = (s.db.connection(), copy.connection());
    let year = s.count("SELECT id FROM fiscal_years WHERE year = 2027");
    assert_eq!(get_voucher(new, id).unwrap(), get_voucher(old, id).unwrap());
    assert_eq!(checks_of(new, id).unwrap(), checks_of(old, id).unwrap());
    assert_eq!(
        get_saob(new, year, 12).unwrap().total,
        get_saob(old, year, 12).unwrap().total
    );
}
