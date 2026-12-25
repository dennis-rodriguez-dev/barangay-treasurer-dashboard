//! Direct bank credits and the computed cashbooks (M3-05 and M3-06,
//! decision 0017, rules 12 and 13): what a credit needs, what the database
//! itself refuses, and that every balance follows from posted records only,
//! once each. Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use chrono::{DateTime, Days, NaiveDate, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::bank_credits::BankCreditDetails;
use treasurer_core::cashbook::Movement;
use treasurer_core::deposits::{
    BankAccountDetails, DepositDetails, DepositSource, OpeningLineDetails,
};
use treasurer_core::receipts::{BookletDetails, ReceiptDetails, ReceiptLineDetails};
use treasurer_core::{BarangayDetails, Money, Role, Signatories, format_iso_date};
use treasurer_storage::accounts::load_account_seed;
use treasurer_storage::bank_accounts::{
    create_bank_account, list_bank_accounts, set_bank_account_active, update_bank_account,
};
use treasurer_storage::bank_credits::{
    cancel_bank_credit, get_bank_credit, list_bank_credits, post_bank_credit, preview_bank_credit,
};
use treasurer_storage::booklets::create_booklet;
use treasurer_storage::cashbook::{Book, Cashbook, cashbook_months, get_cashbook};
use treasurer_storage::deposits::{cancel_deposit, post_deposit, undeposited};
use treasurer_storage::fiscal_years::create_fiscal_year;
use treasurer_storage::funds::load_fund_template;
use treasurer_storage::opening_balances::{OpeningDetails, save_opening_balances, start_months};
use treasurer_storage::profile::{save_barangay_details, save_signatories};
use treasurer_storage::rcds::{cancel_rcd, post_rcd};
use treasurer_storage::receipts::post_receipt;
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser, SAFETY_COPY_FOLDER,
    StorageError, StorageResult,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-pass-1";

struct Setup {
    _dir: TempDir,
    db: Database,
    admin: Actor,
    treasurer: Actor,
    now: DateTime<Utc>,
    booklet: i64,
    next_receipt: i64,
    /// Two bank accounts.
    banks: [i64; 2],
}

/// Fiscal years 2027 and 2028, a booklet and two bank accounts, seen on 28
/// February 2028. The opening balances are not saved yet.
fn setup() -> Setup {
    let dir = TempDir::new().unwrap();
    let mut db = Database::open_or_create(
        &dir.path().join(DATABASE_FILE_NAME),
        &MemoryKeyProvider::new(),
    )
    .unwrap()
    .database;
    Migrator::shipped()
        .run(&mut db, &dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    let admin = Actor {
        user_id: create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", PASSWORD)
            .unwrap()
            .user
            .id,
        role: Role::Administrator,
    };
    let new = NewUser {
        username: "treasurer",
        full_name: "Synthetic Treasurer",
        role: Role::Treasurer,
        password: PASSWORD,
    };
    let treasurer = Actor {
        user_id: create_user(&mut db, &HASHER, &admin, &new).unwrap().user.id,
        role: Role::Treasurer,
    };
    let now = "2028-02-28T02:00:00Z".parse().unwrap();
    for year in [2027, 2028] {
        create_fiscal_year(&mut db, &treasurer, year, now).unwrap();
    }
    load_fund_template(&mut db, &treasurer, now).unwrap();
    load_account_seed(&mut db, &treasurer, now).unwrap();
    let details = BarangayDetails {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Synthetic Town".into(),
        province: "Synthetic Province".into(),
        region: "Synthetic Region".into(),
        ..BarangayDetails::default()
    };
    save_barangay_details(&mut db, &admin, &details, now).unwrap();
    let names = Signatories {
        treasurer_name: "Tess Treasurer".into(),
        ..Signatories::default()
    };
    save_signatories(&mut db, &admin, &names, now).unwrap();
    let details = BookletDetails {
        first: "0001".into(),
        last: "0999".into(),
        received_on: "2027-01-01".into(),
        ..BookletDetails::default()
    };
    let booklet = create_booklet(&mut db, &treasurer, &details, now).unwrap();
    let banks = ["00-1", "00-2"]
        .map(|number| create_bank_account(&mut db, &treasurer, &account(number), now).unwrap());
    Setup {
        _dir: dir,
        db,
        admin,
        treasurer,
        now,
        booklet,
        next_receipt: 1,
        banks,
    }
}

fn account(number: &str) -> BankAccountDetails {
    BankAccountDetails {
        bank_name: "Synthetic Bank".into(),
        branch: String::new(),
        account_name: "Barangay Synthetic".into(),
        account_number: number.into(),
    }
}

fn amount(centavos: i64) -> String {
    Money::from_centavos(centavos).to_string().replace('₱', "")
}

impl Setup {
    fn count(&self, sql: &str) -> i64 {
        self.db
            .connection()
            .query_row(sql, [], |r| r.get(0))
            .unwrap()
    }

    fn period(&self, start: &str) -> i64 {
        self.count(&format!(
            "SELECT id FROM accounting_periods WHERE start_date = '{start}'"
        ))
    }

    /// Opening balances in centavos: cash on hand, then each bank account.
    fn try_open(&mut self, start: &str, on_hand: i64, banks: [i64; 2]) -> StorageResult<bool> {
        let details = OpeningDetails {
            start_period_id: self.period(start),
            lines: (on_hand > 0)
                .then(|| OpeningLineDetails {
                    description: "Old collections".into(),
                    form: "cash".into(),
                    amount: amount(on_hand),
                })
                .into_iter()
                .collect(),
            accounts: self.banks.into_iter().zip(banks.map(amount)).collect(),
        };
        save_opening_balances(&mut self.db, &self.treasurer, &details, self.now)
    }

    fn open(&mut self, start: &str, on_hand: i64, banks: [i64; 2]) {
        self.try_open(start, on_hand, banks).unwrap();
    }

    fn collection_line(&self, centavos: i64) -> ReceiptLineDetails {
        ReceiptLineDetails {
            account_id: self.count("SELECT id FROM accounts WHERE code = '4-02-010'"),
            fund_id: self.count("SELECT id FROM funds WHERE code = 'GF'"),
            amount: amount(centavos),
        }
    }

    fn receipt(&mut self, date: &str, mode: &str, centavos: i64) {
        let only_check = |text: &str| {
            if mode == "check" {
                text.to_owned()
            } else {
                String::new()
            }
        };
        let details = ReceiptDetails {
            booklet_id: self.booklet,
            number: self.next_receipt.to_string(),
            date: date.into(),
            payor: "Synthetic Payor".into(),
            payment_mode: mode.into(),
            check_bank: only_check("Synthetic Bank"),
            check_number: only_check("123"),
            check_date: only_check(date),
            lines: vec![self.collection_line(centavos)],
        };
        post_receipt(&mut self.db, &self.treasurer, &details, false, self.now).unwrap();
        self.next_receipt += 1;
    }

    fn rcd(&mut self, to: &str) -> i64 {
        post_rcd(&mut self.db, &self.treasurer, to, self.now).unwrap()
    }

    fn deposit(&mut self, date: &str, bank: i64, slip: &str, sources: &[DepositSource]) -> i64 {
        let details = DepositDetails {
            date: date.into(),
            bank_account_id: bank,
            reference: slip.into(),
            sources: sources.to_vec(),
        };
        post_deposit(&mut self.db, &self.treasurer, &details, self.now).unwrap()
    }

    /// Everything undeposited, oldest first.
    fn waiting(&self) -> Vec<(DepositSource, i64, String)> {
        undeposited(self.db.connection())
            .unwrap()
            .into_iter()
            .map(|item| (item.source, item.amount.centavos(), item.date))
            .collect()
    }

    fn credit_details(
        &self,
        date: &str,
        bank: i64,
        memo: &str,
        lines: &[i64],
    ) -> BankCreditDetails {
        BankCreditDetails {
            date: date.into(),
            bank_account_id: bank,
            reference: memo.into(),
            source: "National Tax Allotment".into(),
            lines: lines.iter().map(|c| self.collection_line(*c)).collect(),
        }
    }

    fn post(&mut self, details: &BankCreditDetails) -> StorageResult<i64> {
        post_bank_credit(&mut self.db, &self.treasurer, details, self.now)
    }

    fn credit(&mut self, date: &str, bank: i64, memo: &str, centavos: i64) -> i64 {
        let details = self.credit_details(date, bank, memo, &[centavos]);
        self.post(&details).unwrap()
    }

    fn cancel_credit(&mut self, id: i64) -> StorageResult<()> {
        cancel_bank_credit(&mut self.db, &self.treasurer, id, "Wrong amount", self.now)
    }

    fn book(&self, book: Book, month: &str) -> Cashbook {
        get_cashbook(self.db.connection(), book, self.period(month), self.now).unwrap()
    }

    /// Opening, in, out and closing, in centavos.
    fn totals(&self, book: Book, month: &str) -> [i64; 4] {
        let page = self.book(book, month).page;
        [page.opening, page.total_in, page.total_out, page.closing].map(Money::centavos)
    }

    /// Runs `change`, expects a refusal, and checks nothing was written.
    fn refused<T: std::fmt::Debug>(
        &mut self,
        change: impl FnOnce(&mut Self) -> StorageResult<T>,
    ) -> StorageError {
        const ROWS: &str = "SELECT (SELECT count(*) FROM bank_credits) \
             + (SELECT count(*) FROM bank_credits WHERE status = 'posted') \
             + (SELECT count(*) FROM bank_credit_lines) + (SELECT count(*) FROM audit_log)";
        let before = self.count(ROWS);
        let error = change(self).unwrap_err();
        assert_eq!(self.count(ROWS), before, "{error}");
        error
    }

    fn sqlite_refuses(&self, sql: &str, message: &str) {
        let error = self.db.connection().execute(sql, []).unwrap_err();
        assert!(error.to_string().contains(message), "{sql}: {error}");
    }

    fn last_audit(&self) -> (String, String) {
        self.db
            .connection()
            .query_row(
                "SELECT action, coalesce(before_json, '') || coalesce(after_json, '') \
                 FROM audit_log ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }

    fn close(&self, month: &str) {
        self.db
            .connection()
            .execute(
                "UPDATE accounting_periods SET status = 'closed', closed_at = 'x' \
                 WHERE start_date = ?1",
                [month],
            )
            .unwrap();
    }

    fn chain_is_intact(&mut self) -> bool {
        self.db.verify_audit_chain().unwrap().status().is_intact()
    }
}

// ----- Bank credits (M3-05) ----------------------------------------------------

#[test]
fn a_credit_is_posted_listed_and_cancelled_with_its_audit_entries() {
    let mut s = setup();
    let [bank, _] = s.banks;
    s.open("2027-03-01", 0, [0, 0]);
    let details = s.credit_details("2027-03-10", bank, "CM-1", &[10_000_010, 5]);
    let preview = preview_bank_credit(s.db.connection(), &details, s.now).unwrap();
    assert_eq!(preview.credit.total, Money::from_centavos(10_000_015));
    assert_eq!(s.count("SELECT count(*) FROM bank_credits"), 0);

    let id = s.post(&details).unwrap();
    let (credit, lines) = get_bank_credit(s.db.connection(), id).unwrap();
    assert_eq!(credit.total, preview.credit.total);
    assert_eq!(lines, preview.lines);
    assert!(lines[0].label.ends_with("(GF)"));
    let (action, json) = s.last_audit();
    assert_eq!(action, "bank_credits.post");
    for part in ["CM-1", "10000015", "National Tax Allotment", "4-02-010"] {
        assert!(json.contains(part), "{part}");
    }

    let error = s.refused(|s| cancel_bank_credit(&mut s.db, &s.treasurer, id, " ", s.now));
    assert!(error.to_string().contains("reason"), "{error}");
    s.cancel_credit(id).unwrap();
    let (action, json) = s.last_audit();
    assert_eq!(action, "bank_credits.cancel");
    assert!(json.contains("Wrong amount"));
    let error = s.refused(|s| s.cancel_credit(id));
    assert!(error.to_string().contains("already cancelled"), "{error}");

    // The cancelled one stays readable, and it can be recorded again.
    let again = s.post(&details).unwrap();
    let page = list_bank_credits(s.db.connection(), 9).unwrap();
    assert_eq!((page.page, page.total), (1, 2));
    assert_eq!(page.credits[0].id, again);
    assert_eq!(page.credits[1].reason.as_deref(), Some("Wrong amount"));
    assert_eq!(get_bank_credit(s.db.connection(), id).unwrap().1, lines);
    assert!(s.chain_is_intact());
}

#[test]
fn a_credit_is_in_cash_in_bank_only() {
    let mut s = setup();
    let [bank, other] = s.banks;
    s.open("2027-03-01", 1_000, [5_000, 7]);
    let before = s.book(Book::Treasury, "2027-03-01");
    s.credit("2027-03-10", bank, "CM-1", 300);
    assert_eq!(s.book(Book::Treasury, "2027-03-01"), before);
    assert_eq!(
        s.totals(Book::Bank(bank), "2027-03-01"),
        [5_000, 300, 0, 5_300]
    );
    assert_eq!(s.totals(Book::Bank(other), "2027-03-01"), [7, 0, 0, 7]);
    // It is not a collection: nothing to report or deposit.
    assert_eq!(s.waiting().len(), 1);
    let error = post_rcd(&mut s.db, &s.treasurer, "2027-03-31", s.now).unwrap_err();
    assert!(matches!(error, StorageError::NothingToReport), "{error}");
}

#[test]
fn what_stops_a_credit() {
    let mut s = setup();
    let [bank, other] = s.banks;
    let (treasurer, admin, now) = (s.treasurer, s.admin, s.now);
    let good = s.credit_details("2027-03-10", bank, "CM-1", &[100]);
    let error = s.refused(|s| s.post(&good));
    assert!(error.to_string().contains("opening balances"), "{error}");
    s.open("2027-03-01", 0, [0, 0]);
    s.post(&good).unwrap();

    type Change = fn(&mut BankCreditDetails);
    let cases: [(Change, &str); 8] = [
        (|_| (), "already recorded"),
        (|d| d.reference = "cm-1".into(), "already recorded"),
        (|d| d.date = "2027-02-28".into(), "start on 2027-03-01"),
        (|d| d.date = "2028-02-29".into(), "in the future"),
        (|d| d.bank_account_id = 99, "bank account was not found"),
        (
            |d| (d.reference, d.lines[0].fund_id) = ("CM-9".into(), 99),
            "active fund",
        ),
        (
            |d| (d.reference, d.lines[0].account_id) = ("CM-9".into(), 9999),
            "active income account",
        ),
        (|d| d.lines.clear(), "at least one line"),
    ];
    for (change, expected) in cases {
        let mut bad = good.clone();
        change(&mut bad);
        let error = s.refused(|s| s.post(&bad)).to_string();
        assert!(error.contains(expected), "{error}");
    }
    // The same reference on another day or in another account is not a repeat.
    s.credit("2027-03-11", bank, "CM-1", 100);
    let id = s.credit("2027-03-10", other, "CM-1", 100);

    let next = s.credit_details("2027-03-12", bank, "CM-2", &[100]);
    set_bank_account_active(&mut s.db, &treasurer, bank, false, now).unwrap();
    let error = s.refused(|s| s.post(&next));
    assert!(error.to_string().contains("not active"), "{error}");
    set_bank_account_active(&mut s.db, &treasurer, bank, true, now).unwrap();
    for error in [
        s.refused(|s| post_bank_credit(&mut s.db, &admin, &next, now)),
        s.refused(|s| cancel_bank_credit(&mut s.db, &admin, id, "x", now)),
    ] {
        assert!(matches!(error, StorageError::PermissionDenied), "{error}");
    }

    s.close("2027-03-01");
    for error in [
        s.refused(|s| s.post(&next)),
        s.refused(|s| s.cancel_credit(id)),
    ] {
        assert!(error.to_string().contains("month is closed"), "{error}");
    }
}

#[test]
fn a_credit_fixes_its_account_and_the_start_month_stays_before_it() {
    let mut s = setup();
    let [bank, _] = s.banks;
    let (treasurer, now) = (s.treasurer, s.now);
    s.open("2027-03-01", 0, [0, 0]);
    let id = s.credit("2027-04-10", bank, "CM-1", 100);
    let is_used = |s: &Setup| {
        let list = list_bank_accounts(s.db.connection()).unwrap();
        list.iter().any(|a| a.id == bank && a.is_used)
    };
    assert!(is_used(&s));
    let change = account("99");
    let error = s.refused(|s| update_bank_account(&mut s.db, &treasurer, bank, &change, now));
    assert!(matches!(error, StorageError::CodeLocked { .. }), "{error}");
    s.sqlite_refuses(
        &format!("UPDATE bank_accounts SET account_number = '99' WHERE id = {bank}"),
        "is used",
    );

    // The credit does not lock the opening balances, but they stay before it.
    s.open("2027-04-01", 5, [6, 7]);
    let error = s.refused(|s| s.try_open("2027-05-01", 0, [0, 0]));
    assert!(error.to_string().contains("oldest bank credit"), "{error}");
    assert_eq!(start_months(s.db.connection(), s.now).unwrap().len(), 4);
    s.sqlite_refuses(
        "UPDATE opening_balances SET start_date = '2027-05-01'",
        "before the start month",
    );
    s.cancel_credit(id).unwrap();
    assert!(is_used(&s));
    s.open("2027-05-01", 0, [0, 0]);
}

#[test]
fn sqlite_itself_refuses_to_alter_a_credit() {
    let mut s = setup();
    let [bank, other] = s.banks;
    s.open("2027-03-01", 0, [0, 0]);
    let id = s.credit("2027-03-10", bank, "CM-1", 100);
    let other = other.to_string();
    for column in [
        "credit_date = '2027-03-11'",
        "period_id = 1",
        &format!("bank_account_id = {other}"),
        "reference = 'x'",
        "source = 'x'",
        "total_centavos = 1",
        "created_by_user_id = 1",
        "created_at = 'x'",
    ] {
        s.sqlite_refuses(
            &format!(
                "UPDATE bank_credits SET {column}, status = 'cancelled', status_reason = 'x', \
                 status_at = 'x', status_by_user_id = 1"
            ),
            "cannot be changed",
        );
    }
    s.sqlite_refuses("DELETE FROM bank_credits", "cannot be deleted");
    s.sqlite_refuses("DELETE FROM bank_credit_lines", "cannot be deleted");
    s.sqlite_refuses(
        "UPDATE bank_credit_lines SET amount_centavos = 1",
        "cannot be changed",
    );
    s.sqlite_refuses(
        &format!(
            "INSERT INTO bank_credit_lines (credit_id, line_number, account_id, fund_id, \
             amount_centavos) VALUES ({id}, 2, 1, 1, 1)"
        ),
        "more than the bank credit",
    );
    let period = s.period("2027-03-01");
    let insert = |date: &str, memo: &str| {
        format!(
            "INSERT INTO bank_credits (credit_date, period_id, bank_account_id, reference, source, \
             total_centavos, status, created_by_user_id, created_at) \
             VALUES ('{date}', {period}, {bank}, '{memo}', 'x', 1, 'posted', 1, 'x')"
        )
    };
    s.sqlite_refuses(&insert("2027-03-10", "cm-1"), "UNIQUE");
    s.sqlite_refuses(&insert("2027-02-10", "x"), "before the start month");
    s.cancel_credit(id).unwrap();
    s.sqlite_refuses(
        "UPDATE bank_credits SET status_reason = 'y'",
        "cannot be changed",
    );
}

#[test]
fn a_failed_or_untrusted_credit_leaves_nothing_behind() {
    let mut s = setup();
    let [bank, _] = s.banks;
    s.open("2027-03-01", 0, [0, 0]);
    let details = s.credit_details("2027-03-10", bank, "CM-1", &[100, 200]);
    s.db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_late BEFORE INSERT ON main.bank_credit_lines \
             WHEN NEW.line_number = 2 BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END",
        )
        .unwrap();
    s.refused(|s| s.post(&details));
    s.db.connection()
        .execute_batch("DROP TRIGGER fail_late")
        .unwrap();
    let id = s.post(&details).unwrap();
    assert!(s.chain_is_intact());

    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!s.chain_is_intact());
    let other = s.credit_details("2027-03-11", bank, "CM-2", &[1]);
    for error in [
        s.refused(|s| s.post(&other)),
        s.refused(|s| s.cancel_credit(id)),
    ] {
        assert!(matches!(error, StorageError::AuditChainBroken), "{error}");
    }
}

// ----- Cashbooks (M3-06) -------------------------------------------------------

/// Two months worked out by hand:
///
/// | | Treasury | Bank 1 | Bank 2 |
/// | --- | --- | --- | --- |
/// | Opening, March | 1,000.00 | 50,000.00 | 0.00 |
/// | RCD of 2 March, cash 100.10 and check 50.05 | + 150.15 | | |
/// | DS-1, 2 March: old collections and the cash | - 1,100.10 | + 1,100.10 | |
/// | RCD of 5 to 6 March, cash 200.20 | + 200.20 | | |
/// | CM-1, 10 March | | + 100,000.00 | |
/// | DS-2, 31 March: the check | - 50.05 | | + 50.05 |
/// | Closing, March | 200.20 | 151,100.10 | 50.05 |
/// | DS-3, 1 April: the cash of 6 March | - 200.20 | + 200.20 | |
/// | Closing, April | 0.00 | 151,300.30 | 50.05 |
#[test]
fn two_months_match_the_balances_worked_out_by_hand() {
    let mut s = setup();
    let [bank, second] = s.banks;
    s.open("2027-03-01", 100_000, [5_000_000, 0]);
    s.receipt("2027-03-02", "cash", 10_010);
    s.receipt("2027-03-02", "check", 5_005);
    s.rcd("2027-03-02");
    let waiting = s.waiting();
    s.deposit("2027-03-02", bank, "DS-1", &[waiting[0].0, waiting[1].0]);
    s.receipt("2027-03-05", "cash", 20_000);
    s.receipt("2027-03-06", "cash", 20);
    s.rcd("2027-03-06");
    s.credit("2027-03-10", bank, "CM-1", 10_000_000);
    s.deposit("2027-03-31", second, "DS-2", &[waiting[2].0]);
    let rest = s.waiting()[0].0;
    s.deposit("2027-04-01", bank, "DS-3", &[rest]);

    let lines = |book: Book, month: &str| -> Vec<(String, String, String, i64, i64)> {
        s.book(book, month)
            .page
            .lines
            .into_iter()
            .map(|line| {
                let amount = line.entry.amount.centavos();
                (
                    line.entry.date,
                    line.entry.particulars,
                    line.entry.reference,
                    match line.entry.movement {
                        Movement::In => amount,
                        Movement::Out => -amount,
                    },
                    line.balance.centavos(),
                )
            })
            .collect()
    };
    let row = |date: &str, what: &str, reference: &str, amount: i64, balance: i64| {
        (
            date.to_owned(),
            what.to_owned(),
            reference.to_owned(),
            amount,
            balance,
        )
    };
    let to_first = "Deposit to Synthetic Bank 00-1";
    assert_eq!(
        lines(Book::Treasury, "2027-03-01"),
        [
            // On the same day, collections come before the deposit of them.
            row(
                "2027-03-02",
                "Collections of 2027-03-02",
                "2027-03-0001",
                15_015,
                115_015
            ),
            row("2027-03-02", to_first, "DS-1", -110_010, 5_005),
            row(
                "2027-03-06",
                "Collections of 2027-03-05 to 2027-03-06",
                "2027-03-0002",
                20_020,
                25_025
            ),
            row(
                "2027-03-31",
                "Deposit to Synthetic Bank 00-2",
                "DS-2",
                -5_005,
                20_020
            ),
        ]
    );
    assert_eq!(
        lines(Book::Bank(bank), "2027-03-01"),
        [
            row(
                "2027-03-02",
                "Deposit of collections",
                "DS-1",
                110_010,
                5_110_010
            ),
            row(
                "2027-03-10",
                "National Tax Allotment",
                "CM-1",
                10_000_000,
                15_110_010
            ),
        ]
    );
    let march = "2027-03-01";
    let april = "2027-04-01";
    assert_eq!(
        s.totals(Book::Treasury, march),
        [100_000, 35_035, 115_015, 20_020]
    );
    assert_eq!(s.totals(Book::Bank(second), march), [0, 5_005, 0, 5_005]);
    assert_eq!(s.totals(Book::Treasury, april), [20_020, 0, 20_020, 0]);
    assert_eq!(
        s.totals(Book::Bank(bank), april),
        [15_110_010, 20_020, 0, 15_130_030]
    );
    assert_eq!(s.totals(Book::Bank(second), april), [5_005, 0, 0, 5_005]);
}

#[test]
fn receipts_not_in_an_rcd_are_noted_and_not_counted() {
    let mut s = setup();
    s.open("2027-03-01", 0, [0, 0]);
    s.receipt("2027-03-02", "cash", 100);
    s.rcd("2027-03-02");
    s.receipt("2027-03-30", "cash", 25);
    s.receipt("2027-04-02", "cash", 7);
    let noted = |s: &Setup, book: Book, month: &str| {
        let unreported = s.book(book, month).unreported;
        (unreported.count, unreported.total.centavos())
    };
    assert_eq!(s.totals(Book::Treasury, "2027-03-01"), [0, 100, 0, 100]);
    assert_eq!(noted(&s, Book::Treasury, "2027-03-01"), (1, 25));
    assert_eq!(noted(&s, Book::Treasury, "2027-04-01"), (2, 32));
    assert_eq!(noted(&s, Book::Bank(s.banks[0]), "2027-04-01"), (0, 0));
    let march = s.rcd("2027-03-31");
    assert_eq!(noted(&s, Book::Treasury, "2027-04-01"), (1, 7));
    assert_eq!(s.totals(Book::Treasury, "2027-03-01"), [0, 125, 0, 125]);
    // A cancelled RCD leaves the book, and its receipt is noted again.
    cancel_rcd(&mut s.db, &s.treasurer, march, "Wrong date", s.now).unwrap();
    assert_eq!(s.totals(Book::Treasury, "2027-03-01"), [0, 100, 0, 100]);
    assert_eq!(noted(&s, Book::Treasury, "2027-03-01"), (1, 25));
}

#[test]
fn cancelled_records_leave_no_trace_in_a_balance() {
    let mut s = setup();
    let [bank, _] = s.banks;
    s.open("2027-03-01", 500, [900, 0]);
    s.receipt("2027-03-02", "cash", 100);
    s.rcd("2027-03-02");
    let books = |s: &Setup| {
        ["2027-03-01", "2027-04-01"].map(|month| {
            (
                s.book(Book::Treasury, month),
                s.book(Book::Bank(bank), month),
            )
        })
    };
    let before = books(&s);
    let all: Vec<_> = s.waiting().into_iter().map(|item| item.0).collect();
    let deposit = s.deposit("2027-03-03", bank, "DS-1", &all);
    let credit = s.credit("2027-03-03", bank, "CM-1", 5);
    assert_eq!(s.totals(Book::Treasury, "2027-04-01"), [0, 0, 0, 0]);
    assert_eq!(
        s.totals(Book::Bank(bank), "2027-04-01"),
        [1_505, 0, 0, 1_505]
    );
    cancel_deposit(&mut s.db, &s.treasurer, deposit, "Wrong account", s.now).unwrap();
    s.cancel_credit(credit).unwrap();
    assert_eq!(books(&s), before);
}

#[test]
fn a_cashbook_starts_at_the_start_month_and_ends_at_the_current_one() {
    let mut s = setup();
    let c = s.db.connection();
    assert!(cashbook_months(c, s.now).unwrap().is_empty());
    let march = s.period("2027-03-01");
    let error = get_cashbook(c, Book::Treasury, march, s.now).unwrap_err();
    assert!(matches!(error, StorageError::RecordNotFound { .. }));

    s.open("2027-03-01", 5, [6, 7]);
    let c = s.db.connection();
    let months = cashbook_months(c, s.now).unwrap();
    assert_eq!(months.len(), 12);
    assert_eq!(months[0].1, NaiveDate::from_ymd_opt(2028, 2, 1).unwrap());
    assert_eq!(months[11].0, march);
    for outside in ["2027-02-01", "2028-03-01"] {
        assert!(get_cashbook(c, Book::Treasury, s.period(outside), s.now).is_err());
    }
    assert!(get_cashbook(c, Book::Bank(99), march, s.now).is_err());
    assert_eq!(s.totals(Book::Treasury, "2028-02-01"), [5, 0, 0, 5]);
}

/// A small fixed sequence of numbers that look random, so a failure can be
/// repeated.
struct Sequence(u64);

impl Sequence {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limit
    }
}

/// Many mixed RCDs, deposits, credits and cancellations over four months and
/// a year end. The balances kept here by hand, one change at a time, must
/// match the books.
#[test]
fn random_records_always_balance_and_treasury_is_never_negative() {
    for seed in 1..=6 {
        let mut random = Sequence(seed);
        let mut s = setup();
        s.open("2027-11-01", 12_345, [1_000, 0]);
        let (mut treasury, mut in_bank) = (12_345_i64, [1_000_i64, 0]);
        let mut rcds: Vec<(i64, i64)> = Vec::new();
        let mut deposits: Vec<(i64, usize, i64)> = Vec::new();
        let mut credits: Vec<(i64, usize, i64)> = Vec::new();
        let first = NaiveDate::from_ymd_opt(2027, 11, 1).unwrap();
        for day in 0..118 {
            let date = format_iso_date(first + Days::new(day));
            let which = usize::try_from(random.below(2)).unwrap();
            let slip = format!("S-{day}");
            match random.below(6) {
                0 | 1 => {
                    let centavos = i64::try_from(random.below(1_000_000)).unwrap() + 1;
                    let mode = ["cash", "check"][which];
                    s.receipt(&date, mode, centavos);
                    // An RCD must be posted before the month ends.
                    rcds.push((s.rcd(&date), centavos));
                    treasury += centavos;
                }
                2 | 3 => {
                    let mut waiting = s.waiting();
                    waiting.retain(|_| random.below(3) > 0);
                    if waiting.is_empty() {
                        continue;
                    }
                    let sources: Vec<_> = waiting.iter().map(|item| item.0).collect();
                    let total: i64 = waiting.iter().map(|item| item.1).sum();
                    let id = s.deposit(&date, s.banks[which], &slip, &sources);
                    deposits.push((id, which, total));
                    treasury -= total;
                    in_bank[which] += total;
                }
                4 => {
                    let centavos = i64::try_from(random.below(9_000_000)).unwrap() + 1;
                    let id = s.credit(&date, s.banks[which], &slip, centavos);
                    credits.push((id, which, centavos));
                    in_bank[which] += centavos;
                }
                _ if which == 0 && !deposits.is_empty() => {
                    let at = usize::try_from(random.below(deposits.len() as u64)).unwrap();
                    let (id, bank, total) = deposits.remove(at);
                    cancel_deposit(&mut s.db, &s.treasurer, id, "Synthetic", s.now).unwrap();
                    treasury += total;
                    in_bank[bank] -= total;
                }
                _ => {
                    if let Some((id, bank, centavos)) = credits.pop() {
                        s.cancel_credit(id).unwrap();
                        in_bank[bank] -= centavos;
                    }
                }
            }
        }

        let books = [
            (
                Book::Treasury,
                12_345,
                treasury,
                rcds.len() + deposits.len(),
            ),
            (
                Book::Bank(s.banks[0]),
                1_000,
                in_bank[0],
                deposits.iter().chain(&credits).filter(|r| r.1 == 0).count(),
            ),
            (
                Book::Bank(s.banks[1]),
                0,
                in_bank[1],
                deposits.iter().chain(&credits).filter(|r| r.1 == 1).count(),
            ),
        ];
        for (book, start, end, records) in books {
            let mut previous = start;
            let mut entries = 0;
            let mut seen = BTreeSet::new();
            for month in ["2027-11-01", "2027-12-01", "2028-01-01", "2028-02-01"] {
                let page = s.book(book, month).page;
                // Each month opens with the closing of the one before.
                assert_eq!(page.opening.centavos(), previous, "{seed} {book:?} {month}");
                for line in &page.lines {
                    let entry = &line.entry;
                    previous += match entry.movement {
                        Movement::In => entry.amount.centavos(),
                        Movement::Out => -entry.amount.centavos(),
                    };
                    assert_eq!(
                        line.balance.centavos(),
                        previous,
                        "{seed} {book:?} {entry:?}"
                    );
                    assert!(previous >= 0, "{seed} {book:?} {entry:?}");
                    assert_eq!(entry.date[..7], month[..7]);
                    seen.insert(entry.reference.clone());
                }
                entries += page.lines.len();
                assert_eq!(page.closing.centavos(), previous);
            }
            assert_eq!(previous, end, "{seed} {book:?}");
            // Every posted record is there exactly once.
            assert_eq!((entries, seen.len()), (records, records), "{seed} {book:?}");
        }
        assert!(s.chain_is_intact());
    }
}

#[test]
fn a_month_with_1000_entries_is_worked_out_in_under_a_second() {
    let mut s = setup();
    let [bank, _] = s.banks;
    s.open("2027-03-01", 0, [0, 0]);
    let period = s.period("2027-03-01");
    s.db.connection()
        .execute_batch(&format!(
            "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000) \
             INSERT INTO bank_credits (credit_date, period_id, bank_account_id, reference, source, \
             total_centavos, status, created_by_user_id, created_at) \
             SELECT printf('2027-03-%02d', i % 31 + 1), {period}, {bank}, 'CM-' || i, 'Synthetic', \
             i, 'posted', 1, 'x' FROM n"
        ))
        .unwrap();
    let started = Instant::now();
    let page = s.book(Book::Bank(bank), "2027-03-01").page;
    let elapsed = started.elapsed();
    assert_eq!(page.lines.len(), 1000);
    assert_eq!(page.closing, Money::from_centavos(500_500));
    assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
}
