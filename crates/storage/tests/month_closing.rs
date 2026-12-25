//! Closing and reopening months (M3-07, decision 0018): the order, what
//! stops a closing, the balances it keeps, and that nothing can be posted,
//! cancelled or changed in a closed month, even with direct SQL.

#![allow(clippy::unwrap_used, clippy::panic)]

mod books;

use books::*;
use treasurer_core::deposits::{DepositSource, MoneyForm};
use treasurer_core::receipts::ReceiptDetails;
use treasurer_core::{BarangayDetails, Money, Signatories};
use treasurer_storage::bank_accounts::{create_bank_account, update_bank_account};
use treasurer_storage::cashbook::Book;
use treasurer_storage::deposits::cancel_deposit;
use treasurer_storage::month_closing::{
    ClosePreview, close_month, list_months, preview_close_month, reopen_month,
};
use treasurer_storage::opening_balances::get_opening_balances;
use treasurer_storage::profile::{save_barangay_details, save_signatories};
use treasurer_storage::rcds::{cancel_rcd, list_rcds};
use treasurer_storage::receipts::{UnusedReceipt, cancel_unused_receipt, post_receipt};
use treasurer_storage::{Actor, StorageError, StorageResult};

const JAN: &str = "2028-01-01";
const DEC: &str = "2027-12-01";
const NOV: &str = "2027-11-01";

/// Rows that a refused change must not touch.
const ROWS: &str = "SELECT (SELECT count(*) FROM month_closings) \
     + (SELECT count(*) FROM month_closings WHERE reopened_at IS NULL) \
     + (SELECT count(*) FROM month_closing_balances) \
     + (SELECT count(*) FROM accounting_periods WHERE status = 'closed') \
     + (SELECT count(*) FROM audit_log)";

fn try_close(s: &mut Setup, actor: Actor, month: &str) -> StorageResult<()> {
    let id = s.period(month);
    let before = s.count(ROWS);
    let result = close_month(&mut s.db, &actor, id, s.now);
    if result.is_err() {
        assert_eq!(s.count(ROWS), before);
    }
    result
}

fn close(s: &mut Setup, month: &str) -> StorageResult<()> {
    let treasurer = s.treasurer;
    try_close(s, treasurer, month)
}

fn try_reopen(s: &mut Setup, actor: Actor, month: &str, reason: &str) -> StorageResult<()> {
    let id = s.period(month);
    let before = s.count(ROWS);
    let result = reopen_month(&mut s.db, &actor, id, reason, s.now);
    if result.is_err() {
        assert_eq!(s.count(ROWS), before);
    }
    result
}

fn reopen(s: &mut Setup, month: &str) -> StorageResult<()> {
    let admin = s.admin;
    try_reopen(s, admin, month, "Wrong deposit date")
}

fn preview(s: &Setup, month: &str) -> ClosePreview {
    preview_close_month(s.db.connection(), s.period(month), s.now).unwrap()
}

/// The balances of the closing in effect: cash in treasury, then the banks.
fn kept(s: &Setup, month: &str) -> Vec<i64> {
    let mut statement =
        s.db.connection()
            .prepare(
                "SELECT b.balance_centavos FROM month_closing_balances b \
             JOIN month_closings c ON c.id = b.closing_id \
             WHERE c.period_id = ?1 AND c.reopened_at IS NULL ORDER BY b.bank_account_id",
            )
            .unwrap();
    statement
        .query_map([s.period(month)], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// November 2027: ₱1,000.00 on hand and ₱5,000.00 in the first bank, an RCD
/// of ₱700.00 cash and ₱300.00 in a check with its cash deposited, and a
/// ₱20,000.00 bank credit.
fn november() -> Setup {
    let mut s = setup();
    s.open(NOV, 100_000, [500_000, 0]);
    s.receipt("2027-11-05", "cash", 70_000);
    s.receipt("2027-11-05", "check", 30_000);
    let rcd = s.rcd("2027-11-05");
    s.deposit(
        "2027-11-08",
        s.banks[0],
        "S-1",
        &[DepositSource::Rcd {
            id: rcd,
            form: MoneyForm::Cash,
        }],
    );
    s.credit("2027-11-10", s.banks[0], "M-1", 2_000_000);
    s
}

#[test]
fn closing_keeps_every_balance_and_the_next_month_opens_with_it() {
    let mut s = november();
    let seen = preview(&s, NOV);
    let amounts: Vec<i64> = seen.balances.iter().map(|b| b.amount.centavos()).collect();
    // By hand: 1,000 + 700 + 300 - 700 = 1,300; 5,000 + 700 + 20,000 = 25,700.
    assert_eq!(amounts, [130_000, 2_570_000, 0]);
    assert!(seen.blocked.is_empty());
    // Money still on hand is a warning only.
    assert_eq!(seen.warnings.len(), 1);
    assert!(seen.warnings[0].starts_with("₱1,300.00 was still not deposited"));

    close(&mut s, NOV).unwrap();
    assert_eq!(kept(&s, NOV), amounts);
    assert_eq!(s.totals(Book::Treasury, DEC), [130_000, 0, 0, 130_000]);
    let bank = Book::Bank(s.banks[0]);
    assert_eq!(s.totals(bank, DEC), [2_570_000, 0, 0, 2_570_000]);
    let (action, json) = s.last_audit();
    assert_eq!(action, "periods.close");
    assert!(json.contains(r#""status":"open""#) && json.contains(r#""status":"closed""#));
    assert!(json.contains(r#""balance_centavos":2570000"#), "{json}");
    assert!(s.chain_is_intact());
}

#[test]
fn a_month_with_nothing_left_on_hand_closes_without_a_warning() {
    let mut s = setup();
    s.open(NOV, 0, [0, 0]);
    let seen = preview(&s, NOV);
    assert!(seen.blocked.is_empty() && seen.warnings.is_empty());
    close(&mut s, NOV).unwrap();
    assert_eq!(kept(&s, NOV), [0, 0, 0]);
}

#[test]
fn months_close_in_order_across_the_year_end() {
    let mut s = setup();
    // No cashbook, so nothing to close, before the opening balances.
    assert!(list_months(s.db.connection(), s.now).unwrap().is_empty());
    assert!(matches!(
        close(&mut s, NOV).unwrap_err(),
        StorageError::RecordNotFound { what: "month" }
    ));
    s.open(NOV, 0, [100, 0]);
    let next = |s: &Setup| {
        let months = list_months(s.db.connection(), s.now).unwrap();
        let mut next = months.iter().filter(|m| m.is_next_to_close);
        let found = next.next().unwrap().start.to_string();
        assert!(next.next().is_none());
        found
    };
    assert_eq!(next(&s), NOV);
    let error = close(&mut s, DEC).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("close the months before it first")
    );
    close(&mut s, NOV).unwrap();
    let error = close(&mut s, NOV).unwrap_err();
    assert!(error.to_string().contains("already closed"));
    close(&mut s, DEC).unwrap();
    assert_eq!(next(&s), JAN);
    close(&mut s, JAN).unwrap();
    // A month before the start month has no cashbook.
    assert!(matches!(
        close(&mut s, "2027-10-01").unwrap_err(),
        StorageError::RecordNotFound { .. }
    ));
}

#[test]
fn a_month_closes_only_after_its_last_day_in_the_philippines() {
    let mut s = setup();
    s.open("2028-02-01", 0, [0, 0]);
    // 29 February 2028, a leap day, at 11:59 PM and then midnight.
    s.now = "2028-02-29T15:59:00Z".parse().unwrap();
    let error = close(&mut s, "2028-02-01").unwrap_err().to_string();
    assert!(error.contains("has not ended yet"), "{error}");
    assert!(error.contains("29 February 2028"), "{error}");
    s.now = "2028-02-29T16:00:00Z".parse().unwrap();
    close(&mut s, "2028-02-01").unwrap();
}

#[test]
fn every_receipt_must_be_in_an_rcd_first() {
    let mut s = setup();
    s.open(NOV, 0, [0, 0]);
    s.receipt("2027-11-05", "cash", 100);
    // A spoiled form is reported in an RCD too.
    let unused = UnusedReceipt {
        booklet_id: s.booklet,
        number: "2".into(),
        date: "2027-11-30".into(),
        reason: "Torn".into(),
        allow_skipped: false,
    };
    cancel_unused_receipt(&mut s.db, &s.treasurer, &unused, s.now).unwrap();
    s.next_receipt = 3;
    s.receipt("2027-12-01", "cash", 100);
    assert!(preview(&s, NOV).blocked[0].contains("cancelled ones included: 2."));
    s.rcd("2027-11-05");
    assert!(preview(&s, NOV).blocked[0].contains("cancelled ones included: 1."));
    let error = close(&mut s, NOV).unwrap_err();
    assert!(matches!(error, StorageError::MonthNotClosable { .. }));
    s.sqlite_refuses(
        &format!(
            "INSERT INTO month_closings (period_id, barangay_name, municipality, province, \
             treasurer_name, closed_by_user_id, closed_at) \
             VALUES ({}, 'B', '', '', 'T', 1, 'x')",
            s.period(NOV)
        ),
        "a receipt of the month is not in an RCD",
    );
    s.rcd("2027-11-30");
    // The December receipt is not part of November.
    close(&mut s, NOV).unwrap();
}

#[test]
fn a_blank_treasurer_name_stops_the_closing() {
    let mut s = november();
    save_signatories(&mut s.db, &s.admin, &Signatories::default(), s.now).unwrap();
    assert!(preview(&s, NOV).blocked[0].contains("The Treasurer's name is blank"));
    close(&mut s, NOV).unwrap_err();
}

#[test]
fn only_the_treasurer_closes_and_only_the_administrator_reopens() {
    let mut s = november();
    let (admin, treasurer) = (s.admin, s.treasurer);
    assert!(matches!(
        try_close(&mut s, admin, NOV).unwrap_err(),
        StorageError::PermissionDenied
    ));
    close(&mut s, NOV).unwrap();
    assert!(matches!(
        try_reopen(&mut s, treasurer, NOV, "Reason").unwrap_err(),
        StorageError::PermissionDenied
    ));
    reopen(&mut s, NOV).unwrap();
}

#[test]
fn nothing_can_be_posted_or_cancelled_in_a_closed_month() {
    let mut s = november();
    // An RCD that could be cancelled while the month was open.
    s.receipt("2027-11-20", "cash", 100);
    let rcd = s.rcd("2027-11-20");
    assert!(list_rcds(s.db.connection(), 1).unwrap().rcds[0].can_cancel);
    close(&mut s, NOV).unwrap();
    let (treasurer, now) = (s.treasurer, s.now);
    let check = |s: &mut Setup, change: &mut dyn FnMut(&mut Setup) -> StorageError| {
        let before = s.count("SELECT count(*) FROM audit_log");
        let error = change(s).to_string();
        assert!(error.contains("closed") || error.contains("RCD"), "{error}");
        assert_eq!(s.count("SELECT count(*) FROM audit_log"), before);
        error
    };

    let details = ReceiptDetails {
        booklet_id: s.booklet,
        number: "4".into(),
        date: "2027-11-30".into(),
        payor: "Synthetic Payor".into(),
        payment_mode: "cash".into(),
        lines: vec![s.collection_line(100)],
        ..ReceiptDetails::default()
    };
    check(&mut s, &mut |s| {
        post_receipt(&mut s.db, &treasurer, &details, false, now).unwrap_err()
    });
    let error = check(&mut s, &mut |s| {
        cancel_rcd(&mut s.db, &treasurer, rcd, "Reason", now).unwrap_err()
    });
    assert!(error.contains("its month is closed"), "{error}");
    let error = check(&mut s, &mut |s| {
        cancel_deposit(&mut s.db, &treasurer, 1, "Reason", now).unwrap_err()
    });
    assert!(error.contains("its month is closed"), "{error}");
    check(&mut s, &mut |s| s.cancel_credit(1).unwrap_err());
    let credit = s.credit_details("2027-11-30", s.banks[0], "M-2", &[100]);
    check(&mut s, &mut |s| s.post(&credit).unwrap_err());
    // The screen does not offer to cancel the RCD either.
    assert!(!list_rcds(s.db.connection(), 1).unwrap().rcds[0].can_cancel);
    assert_eq!(
        get_opening_balances(s.db.connection())
            .unwrap()
            .unwrap()
            .locked,
        Some("the start month is closed")
    );
    let error = s.try_open(NOV, 1, [0, 0]).unwrap_err();
    assert!(matches!(error, StorageError::OpeningBalancesLocked { .. }));
}

/// The same with direct SQL, bypassing every service. Each statement works
/// on an open month: the control below runs them all.
#[test]
fn sqlite_itself_refuses_changes_in_a_closed_month() {
    let mut s = november();
    let november = s.period(NOV);
    let december = s.period(DEC);
    // A copy of a posted row, with some columns replaced.
    let copy = |s: &Setup, table: &str, replace: &[(&str, String)]| {
        let mut statement =
            s.db.connection()
                .prepare(&format!(
                    "SELECT name FROM pragma_table_info('{table}') WHERE name <> 'id'"
                ))
                .unwrap();
        let columns: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let values: Vec<String> = columns
            .iter()
            .map(|column| {
                replace
                    .iter()
                    .find(|(name, _)| name == column)
                    .map_or_else(|| column.clone(), |(_, value)| value.clone())
            })
            .collect();
        format!(
            "INSERT INTO {table} ({}) SELECT {} FROM {table} ORDER BY id DESC LIMIT 1",
            columns.join(", "),
            values.join(", ")
        )
    };
    let text = |value: &str| format!("'{value}'");
    let mut inserts = Vec::new();
    for (table, date, unique) in [
        (
            "official_receipts",
            "receipt_date",
            vec![("receipt_number", "77".to_owned())],
        ),
        (
            "rcds",
            "to_date",
            vec![("number", text("X-1")), ("serial", "9".into())],
        ),
        ("deposits", "deposit_date", vec![("reference", text("S-9"))]),
        (
            "bank_credits",
            "credit_date",
            vec![("reference", text("M-9"))],
        ),
    ] {
        // Dated in the month; and dated outside it but filed under it.
        for (day, period) in [("2027-11-30", december), ("2027-12-01", november)] {
            let mut replace = unique.clone();
            replace.extend([(date, text(day)), ("period_id", period.to_string())]);
            inserts.push(copy(&s, table, &replace));
        }
    }
    let by = "status_by_user_id = 1, status_at = 'x', status_reason = 'x'";
    let updates = ["bank_credits", "deposits", "rcds"]
        .map(|table| format!("UPDATE {table} SET status = 'cancelled', {by}"));

    // The control: on the open month every one of them is accepted.
    let c = s.db.connection();
    for sql in inserts.iter().chain(&updates) {
        c.execute_batch("SAVEPOINT control").unwrap();
        // An RCD can only be cancelled after its deposit is.
        if sql.starts_with("UPDATE rcds") {
            c.execute(&updates[1], []).unwrap();
        }
        c.execute(sql, [])
            .unwrap_or_else(|error| panic!("{sql}: {error}"));
        c.execute_batch("ROLLBACK TO control; RELEASE control")
            .unwrap();
    }

    close(&mut s, NOV).unwrap();
    for sql in &inserts {
        s.sqlite_refuses(sql, "the month is closed");
    }
    for sql in &updates {
        // Either protection may answer first for the deposited RCD.
        let error = s.db.connection().execute(sql, []).unwrap_err().to_string();
        assert!(
            error.contains("the month is closed") || error.contains("posted deposit"),
            "{sql}: {error}"
        );
    }
    for sql in [
        "UPDATE official_receipts SET payor = 'Changed'",
        "UPDATE opening_balances SET start_date = '2027-12-01'",
        "UPDATE opening_cash_items SET replaced_at = 'x'",
        "INSERT INTO opening_cash_items (description, form, amount_centavos, start_date, \
         created_by_user_id, created_at) VALUES ('x', 'cash', 1, '2027-11-01', 1, 'x')",
        "UPDATE bank_accounts SET opening_centavos = 1",
        "DELETE FROM accounting_periods",
        "DELETE FROM month_closings",
        "DELETE FROM month_closing_balances",
        "UPDATE month_closing_balances SET balance_centavos = 1",
        "UPDATE month_closings SET treasurer_name = 'Someone Else'",
    ] {
        assert!(s.db.connection().execute(sql, []).is_err(), "{sql}");
    }
    let open = "UPDATE accounting_periods SET status = 'open', closed_at = NULL \
                WHERE status = 'closed'";
    s.sqlite_refuses(open, "only with its closing record");
    let closed = "UPDATE accounting_periods SET status = 'closed', closed_at = 'x' \
                  WHERE start_date = '2027-12-01'";
    s.sqlite_refuses(closed, "only with its closing record");
    s.sqlite_refuses(
        &copy(
            &s,
            "month_closing_balances",
            &[("bank_account_id", "99".into())],
        ),
        "the month closing is complete",
    );
    // A closing out of order, and one without all its balances.
    let closing = |month: &str| {
        copy(
            &s,
            "month_closings",
            &[("period_id", s.period(month).to_string())],
        )
    };
    s.sqlite_refuses(&closing(JAN), "months are closed in order");
    s.sqlite_refuses(&closing(NOV), "months are closed in order");
    s.db.connection().execute(&closing(DEC), []).unwrap();
    s.sqlite_refuses(closed, "only with its closing record");
}

#[test]
fn money_from_a_closed_month_is_deposited_in_the_next_one() {
    let mut s = november();
    close(&mut s, NOV).unwrap();
    let check = s
        .waiting()
        .into_iter()
        .find(|(source, ..)| {
            matches!(
                source,
                DepositSource::Rcd {
                    form: MoneyForm::Check,
                    ..
                }
            )
        })
        .unwrap();
    let id = s.deposit("2027-12-02", s.banks[1], "S-2", &[check.0]);
    assert_eq!(s.totals(Book::Treasury, DEC), [130_000, 0, 30_000, 100_000]);
    assert_eq!(s.totals(Book::Treasury, NOV)[3], 130_000);
    // The opening money too, and both can still be cancelled in December.
    let opening = s.waiting()[0].0;
    s.deposit("2027-12-03", s.banks[1], "S-3", &[opening]);
    cancel_deposit(&mut s.db, &s.treasurer, id, "Wrong slip", s.now).unwrap();
    close(&mut s, DEC).unwrap();
    assert_eq!(kept(&s, DEC), [30_000, 2_570_000, 100_000]);
    assert_eq!(kept(&s, NOV), [130_000, 2_570_000, 0]);
}

#[test]
fn only_the_newest_closed_month_reopens_and_always_with_a_reason() {
    let mut s = november();
    let error = reopen(&mut s, NOV).unwrap_err();
    assert!(error.to_string().contains("it is not closed"));
    close(&mut s, NOV).unwrap();
    close(&mut s, DEC).unwrap();
    let error = reopen(&mut s, NOV).unwrap_err();
    assert!(error.to_string().contains("only the newest closed month"));
    s.sqlite_refuses(
        &format!(
            "UPDATE month_closings SET reopened_by_user_id = 1, reopened_at = 'x', \
             reopen_reason = 'x' WHERE period_id = {}",
            s.period(NOV)
        ),
        "only the newest closed month",
    );
    let admin = s.admin;
    for blank in ["", "   "] {
        try_reopen(&mut s, admin, DEC, blank).unwrap_err();
    }
    reopen(&mut s, DEC).unwrap();
    let (action, json) = s.last_audit();
    assert_eq!(action, "periods.reopen");
    assert!(json.contains(r#""reason":"Wrong deposit date""#), "{json}");
    reopen(&mut s, NOV).unwrap();

    // Who, when and why stay on record, and nothing is closed any more.
    let months = list_months(s.db.connection(), s.now).unwrap();
    assert!(months.iter().all(|m| !m.is_closed() && !m.is_newest_closed));
    let closing = months.last().unwrap().closing.clone().unwrap();
    assert_eq!(closing.closed.by, "Synthetic Treasurer");
    let (event, reason) = closing.reopened.unwrap();
    assert_eq!(
        (event.by.as_str(), reason.as_str()),
        ("Ana Admin", "Wrong deposit date")
    );
    assert_eq!(s.count("SELECT count(*) FROM month_closings"), 2);
    // A reopened closing is final.
    assert!(
        s.db.connection()
            .execute("UPDATE month_closings SET reopen_reason = 'Changed'", [])
            .is_err()
    );
}

#[test]
fn closing_again_gives_identical_balances_and_a_correction_carries_forward() {
    let mut s = november();
    close(&mut s, NOV).unwrap();
    let first = kept(&s, NOV);
    reopen(&mut s, NOV).unwrap();
    // While it is open the next month is computed from the records again.
    assert_eq!(s.totals(Book::Treasury, DEC)[0], first[0]);
    close(&mut s, NOV).unwrap();
    assert_eq!(kept(&s, NOV), first);

    reopen(&mut s, NOV).unwrap();
    s.cancel_credit(1).unwrap();
    s.credit("2027-11-10", s.banks[0], "M-1", 2_000_001);
    close(&mut s, NOV).unwrap();
    assert_eq!(kept(&s, NOV), [first[0], first[1] + 1, 0]);
    assert_eq!(s.totals(Book::Bank(s.banks[0]), DEC)[0], first[1] + 1);
    // Every closing is still there with its own balances.
    assert_eq!(s.count("SELECT count(*) FROM month_closings"), 3);
    assert_eq!(s.count("SELECT count(*) FROM month_closing_balances"), 9);
    assert!(s.chain_is_intact());
}

/// The books must read the same whether or not the earlier months are
/// closed.
#[test]
fn closing_changes_no_balance_in_any_book() {
    let mut s = november();
    s.receipt("2027-12-31", "cash", 1);
    s.rcd("2027-12-31");
    s.receipt("2028-01-01", "cash", 9_999);
    s.rcd("2028-01-01");
    s.credit("2028-01-31", s.banks[1], "M-3", 12_345);
    let books = [
        Book::Treasury,
        Book::Bank(s.banks[0]),
        Book::Bank(s.banks[1]),
    ];
    let pages = |s: &Setup| {
        let mut all = Vec::new();
        for month in [NOV, DEC, JAN, "2028-02-01"] {
            all.extend(books.map(|book| s.book(book, month).page));
        }
        all
    };
    let open = pages(&s);
    for month in [NOV, DEC, JAN] {
        close(&mut s, month).unwrap();
        assert_eq!(pages(&s), open, "{month}");
    }
}

#[test]
fn a_closed_month_reprints_the_same_after_the_names_change() {
    let mut s = november();
    let bank = Book::Bank(s.banks[1]);
    close(&mut s, NOV).unwrap();
    let printed = [s.book(Book::Treasury, NOV), s.book(bank, NOV)];
    assert_eq!(printed[0].names.treasurer_name, "Tess Treasurer");
    assert!(printed[0].closed_at.is_some());

    let details = BarangayDetails {
        barangay_name: "Barangay Renamed".into(),
        municipality: "Other Town".into(),
        province: "Other Province".into(),
        region: "Other Region".into(),
        ..BarangayDetails::default()
    };
    save_barangay_details(&mut s.db, &s.admin, &details, s.now).unwrap();
    let names = Signatories {
        treasurer_name: "New Treasurer".into(),
        ..Signatories::default()
    };
    save_signatories(&mut s.db, &s.admin, &names, s.now).unwrap();
    // The second account was never used, so its details can still change.
    let mut changed = account("00-9");
    changed.bank_name = "Renamed Bank".into();
    update_bank_account(&mut s.db, &s.treasurer, s.banks[1], &changed, s.now).unwrap();

    assert_eq!(s.book(Book::Treasury, NOV), printed[0]);
    assert_eq!(s.book(bank, NOV), printed[1]);
    let december = s.book(bank, DEC);
    assert_eq!(december.names.barangay_name, "Barangay Renamed");
    assert_eq!(december.account.unwrap().bank_name, "Renamed Bank");
    assert_eq!(december.closed_at, None);
}

#[test]
fn an_account_added_after_a_closing_opens_at_zero() {
    let mut s = november();
    close(&mut s, NOV).unwrap();
    let added = create_bank_account(&mut s.db, &s.treasurer, &account("00-3"), s.now).unwrap();
    s.credit("2027-12-01", added, "M-7", 500);
    assert_eq!(s.totals(Book::Bank(added), NOV), [0, 0, 0, 0]);
    assert_eq!(s.totals(Book::Bank(added), DEC), [0, 500, 0, 500]);
    close(&mut s, DEC).unwrap();
    assert_eq!(kept(&s, DEC), [130_000, 2_570_000, 0, 500]);
    // The older closing can still be reached and reopened.
    reopen(&mut s, DEC).unwrap();
    reopen(&mut s, NOV).unwrap();
    close(&mut s, NOV).unwrap();
    assert_eq!(kept(&s, NOV), [130_000, 2_570_000, 0, 0]);
    assert_eq!(
        s.book(Book::Treasury, DEC).page.opening,
        Money::from_centavos(130_000)
    );
}
