//! Bank accounts, opening balances and deposits (M3-01 to M3-04, decision
//! 0017): what can be saved and changed, what a deposit covers, the lock on
//! deposited RCDs, and what the database itself refuses. Synthetic data,
//! temporary folders, in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::deposits::{
    BankAccountDetails, DepositDetails, DepositSource, MoneyForm, OpeningLineDetails,
};
use treasurer_core::receipts::{BookletDetails, ReceiptDetails, ReceiptLineDetails};
use treasurer_core::{BarangayDetails, Money, Role, Signatories};
use treasurer_storage::accounts::load_account_seed;
use treasurer_storage::bank_accounts::{
    create_bank_account, list_bank_accounts, set_bank_account_active, update_bank_account,
};
use treasurer_storage::booklets::create_booklet;
use treasurer_storage::deposits::{
    cancel_deposit, deposits_of_rcd, get_deposit, list_deposits, post_deposit, preview_deposit,
    undeposited,
};
use treasurer_storage::fiscal_years::create_fiscal_year;
use treasurer_storage::funds::load_fund_template;
use treasurer_storage::opening_balances::{
    OpeningDetails, get_opening_balances, save_opening_balances, start_months,
};
use treasurer_storage::profile::{save_barangay_details, save_signatories};
use treasurer_storage::rcds::{cancel_rcd, get_rcd, post_rcd};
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
    /// The first bank account.
    bank: i64,
}

fn at(text: &str) -> DateTime<Utc> {
    format!("{text}T02:00:00Z").parse().unwrap()
}

fn setup() -> Setup {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let mut db = Database::open_or_create(&dir.path().join(DATABASE_FILE_NAME), &keys)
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
    let now = at("2027-04-20");
    create_fiscal_year(&mut db, &treasurer, 2027, now).unwrap();
    load_fund_template(&mut db, &treasurer, now).unwrap();
    load_account_seed(&mut db, &treasurer, now).unwrap();
    let mut s = Setup {
        _dir: dir,
        db,
        admin,
        treasurer,
        now,
        booklet: 0,
        bank: 0,
    };
    let details = BarangayDetails {
        barangay_name: "Barangay Synthetic".into(),
        municipality: "Synthetic Town".into(),
        province: "Synthetic Province".into(),
        region: "Synthetic Region".into(),
        ..BarangayDetails::default()
    };
    save_barangay_details(&mut s.db, &s.admin, &details, now).unwrap();
    let names = Signatories {
        treasurer_name: "Tess Treasurer".into(),
        ..Signatories::default()
    };
    save_signatories(&mut s.db, &s.admin, &names, now).unwrap();
    let details = BookletDetails {
        first: "0000051".into(),
        last: "0000090".into(),
        received_on: "2027-03-01".into(),
        ..BookletDetails::default()
    };
    s.booklet = create_booklet(&mut s.db, &s.treasurer, &details, now).unwrap();
    s.bank = s.new_bank("00-1234-5").unwrap();
    s
}

fn bank_details(number: &str) -> BankAccountDetails {
    BankAccountDetails {
        bank_name: "Synthetic Bank".into(),
        branch: "Main".into(),
        account_name: "Barangay Synthetic".into(),
        account_number: number.into(),
    }
}

fn cash(id: i64) -> DepositSource {
    DepositSource::Rcd {
        id,
        form: MoneyForm::Cash,
    }
}

fn check(id: i64) -> DepositSource {
    DepositSource::Rcd {
        id,
        form: MoneyForm::Check,
    }
}

fn line(description: &str, form: &str, amount: &str) -> OpeningLineDetails {
    OpeningLineDetails {
        description: description.into(),
        form: form.into(),
        amount: amount.into(),
    }
}

impl Setup {
    fn new_bank(&mut self, number: &str) -> StorageResult<i64> {
        create_bank_account(
            &mut self.db,
            &self.treasurer,
            &bank_details(number),
            self.now,
        )
    }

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

    /// Opening balances from `start`, with the same balance in each account.
    fn opening(&self, start: &str, lines: &[OpeningLineDetails], bank: &str) -> OpeningDetails {
        OpeningDetails {
            start_period_id: self.period(start),
            lines: lines.to_vec(),
            accounts: list_bank_accounts(self.db.connection())
                .unwrap()
                .iter()
                .map(|account| (account.id, bank.to_owned()))
                .collect(),
        }
    }

    fn save(&mut self, details: &OpeningDetails) -> StorageResult<bool> {
        save_opening_balances(&mut self.db, &self.treasurer, details, self.now)
    }

    fn start(&mut self, start: &str) {
        let details = self.opening(start, &[], "0");
        self.save(&details).unwrap();
    }

    fn receipt(
        &mut self,
        number: &str,
        date: &str,
        mode: &str,
        amount: &str,
    ) -> StorageResult<i64> {
        let is_check = mode == "check";
        let only_check = |text: &str| {
            if is_check {
                text.to_owned()
            } else {
                String::new()
            }
        };
        let details = ReceiptDetails {
            booklet_id: self.booklet,
            number: number.into(),
            date: date.into(),
            payor: "Synthetic Payor".into(),
            payment_mode: mode.into(),
            check_bank: only_check("Synthetic Bank"),
            check_number: only_check("123"),
            check_date: only_check(date),
            lines: vec![ReceiptLineDetails {
                account_id: self.count("SELECT id FROM accounts WHERE code = '4-02-010'"),
                fund_id: self.count("SELECT id FROM funds WHERE code = 'GF'"),
                amount: amount.into(),
            }],
        };
        post_receipt(&mut self.db, &self.treasurer, &details, true, self.now)
    }

    fn rcd(&mut self, to: &str) -> i64 {
        post_rcd(&mut self.db, &self.treasurer, to, self.now).unwrap()
    }

    /// RCD 1, 2 March, 100.10 in cash and 50.05 in checks; RCD 2, 5 March,
    /// 200.20 in cash. The start month is March, with nothing on hand.
    fn two_rcds(&mut self) -> (i64, i64) {
        self.start("2027-03-01");
        self.receipt("51", "2027-03-02", "cash", "100.10").unwrap();
        self.receipt("52", "2027-03-02", "check", "50.05").unwrap();
        let first = self.rcd("2027-03-02");
        self.receipt("53", "2027-03-05", "cash", "200.20").unwrap();
        (first, self.rcd("2027-03-05"))
    }

    fn details(&self, date: &str, sources: &[DepositSource]) -> DepositDetails {
        DepositDetails {
            date: date.into(),
            bank_account_id: self.bank,
            reference: "DS-1".into(),
            sources: sources.to_vec(),
        }
    }

    fn deposit(&mut self, date: &str, sources: &[DepositSource]) -> StorageResult<i64> {
        let details = self.details(date, sources);
        post_deposit(&mut self.db, &self.treasurer, &details, self.now)
    }

    fn cancel(&mut self, id: i64) -> StorageResult<()> {
        cancel_deposit(&mut self.db, &self.treasurer, id, "Wrong account", self.now)
    }

    fn cancel_rcd(&mut self, id: i64) -> StorageResult<()> {
        cancel_rcd(&mut self.db, &self.treasurer, id, "Wrong date", self.now)
    }

    fn waiting(&self) -> Vec<(DepositSource, i64)> {
        undeposited(self.db.connection())
            .unwrap()
            .iter()
            .map(|item| (item.source, item.amount.centavos()))
            .collect()
    }

    /// Runs `change`, expects a refusal, and checks nothing was written.
    fn refused<T: std::fmt::Debug>(
        &mut self,
        change: impl FnOnce(&mut Self) -> StorageResult<T>,
    ) -> StorageError {
        let rows = |s: &Self| -> Vec<i64> {
            [
                "count(*) FROM bank_accounts",
                "count(*) FROM bank_accounts WHERE is_active = 1",
                "coalesce(sum(opening_centavos), 0) FROM bank_accounts",
                "count(*) FROM opening_balances",
                "count(*) FROM opening_cash_items",
                "count(*) FROM opening_cash_items WHERE replaced_at IS NULL",
                "count(*) FROM deposits",
                "count(*) FROM deposits WHERE status = 'posted'",
                "count(*) FROM deposit_items",
                "count(*) FROM rcds WHERE status = 'posted'",
                "count(*) FROM official_receipts",
                "count(*) FROM audit_log",
            ]
            .iter()
            .map(|sql| s.count(&format!("SELECT {sql}")))
            .collect()
        };
        let before = rows(self);
        let error = change(self).unwrap_err();
        assert_eq!(rows(self), before, "{error}");
        error
    }

    /// Checks that SQLite refuses `sql` with `message`.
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

    fn chain_is_intact(&mut self) -> bool {
        self.db.verify_audit_chain().unwrap().status().is_intact()
    }
}

// ----- Bank accounts (M3-01) ---------------------------------------------------

#[test]
fn a_bank_account_is_added_edited_and_deactivated() {
    let mut s = setup();
    let (treasurer, now, bank) = (s.treasurer, s.now, s.bank);
    let mut details = bank_details("00-1234-6");
    assert!(update_bank_account(&mut s.db, &treasurer, bank, &details, now).unwrap());
    let (action, json) = s.last_audit();
    assert_eq!(action, "bank_accounts.update");
    assert!(json.contains("00-1234-5") && json.contains("00-1234-6"));
    // Saving the same details again records nothing.
    let entries = s.count("SELECT count(*) FROM audit_log");
    assert!(!update_bank_account(&mut s.db, &treasurer, bank, &details, now).unwrap());
    assert!(!set_bank_account_active(&mut s.db, &treasurer, bank, true, now).unwrap());
    assert_eq!(s.count("SELECT count(*) FROM audit_log"), entries);

    // The same number at the same bank, typed another way.
    details.bank_name = "SYNTHETIC BANK".into();
    details.account_number = "0012346".into();
    let error = s.refused(|s| create_bank_account(&mut s.db, &treasurer, &details, now));
    assert!(matches!(error, StorageError::BankAccountTaken));
    details.bank_name = "Another Bank".into();
    create_bank_account(&mut s.db, &treasurer, &details, now).unwrap();

    set_bank_account_active(&mut s.db, &treasurer, bank, false, now).unwrap();
    assert_eq!(s.last_audit().0, "bank_accounts.deactivate");
    let list = list_bank_accounts(s.db.connection()).unwrap();
    assert_eq!(list.len(), 2);
    assert!(!list[1].is_active && list[1].id == bank);
    assert!(s.chain_is_intact());
}

#[test]
fn a_used_account_keeps_its_bank_and_number() {
    // Used by an opening balance, then by a deposit, even a cancelled one.
    for by_deposit in [false, true] {
        let mut s = setup();
        let (treasurer, now, bank) = (s.treasurer, s.now, s.bank);
        if by_deposit {
            let (rcd, _) = s.two_rcds();
            let id = s.deposit("2027-03-06", &[cash(rcd)]).unwrap();
            s.cancel(id).unwrap();
        } else {
            let details = s.opening("2027-03-01", &[], "0.01");
            s.save(&details).unwrap();
        }
        assert!(list_bank_accounts(s.db.connection()).unwrap()[0].is_used);
        let mut details = bank_details("99");
        let error = s.refused(|s| update_bank_account(&mut s.db, &treasurer, bank, &details, now));
        assert!(matches!(error, StorageError::CodeLocked { .. }));
        s.sqlite_refuses("UPDATE bank_accounts SET account_number = '99'", "is used");
        s.sqlite_refuses("UPDATE bank_accounts SET bank_name = 'x'", "is used");
        // The rest can still change.
        details = bank_details("00-1234-5");
        details.branch = "New branch".into();
        assert!(update_bank_account(&mut s.db, &treasurer, bank, &details, now).unwrap());
        s.sqlite_refuses("DELETE FROM bank_accounts", "cannot be deleted");
    }
}

// ----- Opening balances (M3-02) ------------------------------------------------

#[test]
fn opening_balances_are_saved_corrected_and_audited() {
    let mut s = setup();
    assert!(get_opening_balances(s.db.connection()).unwrap().is_none());
    // January to April have begun by 20 April.
    let months = start_months(s.db.connection(), s.now).unwrap();
    assert_eq!(months.len(), 4);

    let lines = [
        line("RCD 12", "cash", "1,000.00"),
        line("RCD 12", "check", "50.05"),
    ];
    let mut details = s.opening("2027-02-01", &lines, "50,000.10");
    assert!(s.save(&details).unwrap());
    let saved = get_opening_balances(s.db.connection()).unwrap().unwrap();
    assert_eq!(saved.start_date, "2027-02-01");
    assert_eq!(saved.lines.len(), 2);
    assert_eq!(saved.locked, None);
    let bank = &list_bank_accounts(s.db.connection()).unwrap()[0];
    assert_eq!(bank.opening, Money::from_centavos(5_000_010));
    // The same again records nothing.
    let entries = s.count("SELECT count(*) FROM audit_log");
    assert!(!s.save(&details).unwrap());
    assert_eq!(s.count("SELECT count(*) FROM audit_log"), entries);

    details = s.opening("2027-03-01", &lines[..1], "0");
    assert!(s.save(&details).unwrap());
    let (action, json) = s.last_audit();
    assert_eq!(action, "opening_balances.save");
    for part in ["2027-02-01", "2027-03-01", "5005", "5000010"] {
        assert!(json.contains(part), "{part}");
    }
    let saved = get_opening_balances(s.db.connection()).unwrap().unwrap();
    assert_eq!(
        (saved.start_date.as_str(), saved.lines.len()),
        ("2027-03-01", 1)
    );
    s.sqlite_refuses("DELETE FROM opening_balances", "cannot be deleted");
    s.sqlite_refuses("DELETE FROM opening_cash_items", "cannot be deleted");
    s.sqlite_refuses(
        "UPDATE opening_cash_items SET amount_centavos = 1",
        "cannot be changed",
    );
    assert!(s.chain_is_intact());
}

#[test]
fn the_start_month_has_begun_and_is_not_after_the_oldest_receipt() {
    let mut s = setup();
    for start in ["2027-05-01", "2027-12-01"] {
        let details = s.opening(start, &[], "0");
        let error = s.refused(|s| s.save(&details));
        assert!(matches!(error, StorageError::StartMonthRefused { .. }));
    }
    s.receipt("51", "2027-03-02", "cash", "10").unwrap();
    let details = s.opening("2027-04-01", &[], "0");
    let error = s.refused(|s| s.save(&details));
    assert!(error.to_string().contains("2027-03-02"), "{error}");
    // A month before the oldest receipt is allowed.
    s.start("2027-02-01");
    s.start("2027-03-01");
    s.sqlite_refuses(
        "UPDATE opening_balances SET start_date = '2027-04-01'",
        "before the start month",
    );
}

#[test]
fn nothing_can_be_dated_before_the_start_month() {
    let mut s = setup();
    let (treasurer, now) = (s.treasurer, s.now);
    let details = BookletDetails {
        first: "0000101".into(),
        last: "0000110".into(),
        received_on: "2027-01-01".into(),
        ..BookletDetails::default()
    };
    s.booklet = create_booklet(&mut s.db, &treasurer, &details, now).unwrap();
    s.start("2027-03-01");
    let error = s.refused(|s| s.receipt("101", "2027-02-28", "cash", "10"));
    assert!(error.to_string().contains("start on 2027-03-01"), "{error}");
    s.receipt("101", "2027-03-01", "cash", "10").unwrap();
    let period = s.period("2027-02-01");
    s.sqlite_refuses(
        &format!(
            "INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
             total_centavos, status, status_reason, status_at, status_by_user_id, \
             created_by_user_id, created_at) VALUES ({}, 102, '2027-02-28', {period}, 0, \
             'cancelled', 'x', 'x', 1, 1, 'x')",
            s.booklet
        ),
        "before the start month",
    );
    let rcd = s.rcd("2027-03-01");
    let error = s.refused(|s| s.deposit("2027-02-28", &[cash(rcd)]));
    assert!(error.to_string().contains("start on 2027-03-01"), "{error}");
    s.sqlite_refuses(
        &format!(
            "INSERT INTO deposits (deposit_date, period_id, bank_account_id, reference, \
             item_count, total_centavos, status, created_by_user_id, created_at) \
             VALUES ('2027-02-28', {period}, 1, 'x', 1, 1, 'posted', 1, 'x')"
        ),
        "before the start month",
    );
}

#[test]
fn every_bank_account_needs_its_opening_balance() {
    let mut s = setup();
    let second = s.new_bank("77").unwrap();
    let full = s.opening("2027-03-01", &[], "5");
    let mut missing = full.clone();
    missing.accounts.pop();
    let mut unknown = full.clone();
    unknown.accounts.push((999, "5".into()));
    let mut twice = full.clone();
    twice.accounts[0].0 = second;
    twice.accounts[1].0 = second;
    let mut negative = full.clone();
    negative.accounts[0].1 = "-5".into();
    for bad in [missing, unknown, twice, negative] {
        s.refused(|s| s.save(&bad));
    }
    assert!(s.save(&full).unwrap());
}

#[test]
fn a_deposit_of_the_money_on_hand_locks_the_opening_balances_until_cancelled() {
    let mut s = setup();
    let details = s.opening("2027-03-01", &[line("RCD 12", "cash", "1,000")], "10");
    s.save(&details).unwrap();
    let (source, amount) = s.waiting()[0];
    assert_eq!(amount, 100_000);
    let id = s.deposit("2027-03-01", &[source]).unwrap();
    assert!(s.waiting().is_empty());
    let corrected = s.opening("2027-02-01", &[line("RCD 12", "cash", "900")], "20");
    let error = s.refused(|s| s.save(&corrected));
    assert!(matches!(error, StorageError::OpeningBalancesLocked { .. }));
    for sql in [
        "UPDATE opening_balances SET start_date = '2027-01-01'",
        "UPDATE opening_cash_items SET replaced_at = 'x'",
        "INSERT INTO opening_cash_items (description, form, amount_centavos, start_date, \
         created_by_user_id, created_at) VALUES ('x', 'cash', 1, '2027-03-01', 1, 'x')",
        "UPDATE bank_accounts SET opening_centavos = 1",
        "INSERT INTO bank_accounts (bank_name, branch, account_name, account_number, \
         opening_centavos, created_by_user_id, created_at, updated_at) \
         VALUES ('x', '', 'x', '9', 1, 1, 'x', 'x')",
    ] {
        s.sqlite_refuses(sql, "uses the opening balances");
    }

    let covered = get_deposit(s.db.connection(), id).unwrap().1;
    s.cancel(id).unwrap();
    s.save(&corrected).unwrap();
    assert_eq!(s.waiting().len(), 1);
    assert_eq!(s.waiting()[0].1, 90_000);
    // The replaced line can't be deposited, and the cancelled deposit still
    // shows what it covered.
    let error = s.refused(|s| s.deposit("2027-03-01", &[source]));
    assert!(matches!(error, StorageError::DepositRefused { .. }));
    let (deposit, items) = get_deposit(s.db.connection(), id).unwrap();
    assert_eq!(deposit.reason.as_deref(), Some("Wrong account"));
    assert_eq!(items[0].amount, Money::from_centavos(100_000));
    // Its date too, although the start month was corrected.
    assert_eq!(items, covered);
    assert_eq!(items[0].date, "2027-03-01");
    assert!(s.chain_is_intact());
}

#[test]
fn a_deposit_of_an_rcd_leaves_the_opening_balances_correctable() {
    let mut s = setup();
    let (rcd, _) = s.two_rcds();
    let id = s.deposit("2027-03-06", &[cash(rcd)]).unwrap();
    let records = |s: &Setup| {
        let c = s.db.connection();
        (
            get_deposit(c, id).unwrap(),
            get_rcd(c, rcd).unwrap(),
            deposits_of_rcd(c, rcd).unwrap(),
        )
    };
    let before = records(&s);
    let details = s.opening("2027-02-01", &[line("Old", "cash", "5")], "7");
    assert!(s.save(&details).unwrap());
    // The correction is audited, and changes no deposit or RCD.
    assert_eq!(s.last_audit().0, "opening_balances.save");
    assert_eq!(records(&s), before);
    assert!(s.chain_is_intact());
    // A closed start month locks them.
    // Test set-up only: closing itself is tested in month_closing.rs.
    s.db.connection()
        .execute_batch(
            "DROP TRIGGER accounting_periods_closed_by_closing; \
             UPDATE accounting_periods SET status = 'closed', closed_at = 'x' \
             WHERE start_date = '2027-02-01'",
        )
        .unwrap();
    let details = s.opening("2027-02-01", &[], "7");
    let error = s.refused(|s| s.save(&details));
    assert!(error.to_string().contains("closed"), "{error}");
}

// ----- Deposits (M3-03) --------------------------------------------------------

#[test]
fn a_deposit_equals_what_it_covers_and_nothing_is_deposited_twice() {
    let mut s = setup();
    let (first, second) = s.two_rcds();
    assert_eq!(
        s.waiting(),
        [
            (cash(first), 10_010),
            (check(first), 5_005),
            (cash(second), 20_020)
        ]
    );
    let details = s.details("2027-03-05", &[cash(second), cash(first)]);
    let preview = preview_deposit(s.db.connection(), &details, s.now).unwrap();
    assert_eq!(preview.total, Money::from_centavos(30_030));
    assert_eq!(s.count("SELECT count(*) FROM deposits"), 0);

    let id = s
        .deposit("2027-03-05", &[cash(second), cash(first)])
        .unwrap();
    let (deposit, items) = get_deposit(s.db.connection(), id).unwrap();
    assert_eq!(items, preview.items);
    assert_eq!(deposit.total, preview.total);
    let sum = Money::checked_sum(items.iter().map(|item| item.amount)).unwrap();
    assert_eq!(sum, deposit.total);
    let (action, json) = s.last_audit();
    assert_eq!(action, "deposits.post");
    assert!(json.contains("30030") && json.contains("DS-1"));

    // The checks are still free; the cash is not.
    assert_eq!(s.waiting(), [(check(first), 5_005)]);
    let error = s.refused(|s| s.deposit("2027-03-06", &[check(first), cash(first)]));
    assert!(matches!(error, StorageError::DepositRefused { .. }));
    // The second RCD has no checks at all.
    s.refused(|s| s.deposit("2027-03-06", &[check(second)]));
    s.deposit("2027-03-06", &[check(first)]).unwrap();
    assert!(s.waiting().is_empty());
    assert!(s.chain_is_intact());
}

#[test]
fn what_stops_a_deposit() {
    let mut s = setup();
    let (treasurer, now, bank) = (s.treasurer, s.now, s.bank);
    let (first, second) = s.two_rcds();
    let mut refused = |date: &str, sources: &[DepositSource], expected: &str| {
        let error = s.refused(|s| s.deposit(date, sources));
        assert!(error.to_string().contains(expected), "{error}");
    };
    refused(
        "2027-03-04",
        &[cash(first), cash(second)],
        "up to 2027-03-05",
    );
    refused("2027-04-21", &[cash(first)], "in the future");
    refused("2027-03-06", &[], "at least one");
    refused("2027-03-06", &[cash(999)], "no longer posted");
    refused("2027-03-06", &[cash(first), cash(first)], "twice");

    set_bank_account_active(&mut s.db, &treasurer, bank, false, now).unwrap();
    let error = s.refused(|s| s.deposit("2027-03-06", &[cash(first)]));
    assert!(error.to_string().contains("not active"), "{error}");
    set_bank_account_active(&mut s.db, &treasurer, bank, true, now).unwrap();

    let id = s.deposit("2027-03-06", &[cash(first)]).unwrap();
    // Test set-up only: closing itself is tested in month_closing.rs.
    s.db.connection()
        .execute_batch(
            "DROP TRIGGER accounting_periods_closed_by_closing; \
             UPDATE accounting_periods SET status = 'closed', closed_at = 'x' \
             WHERE start_date = '2027-03-01'",
        )
        .unwrap();
    let error = s.refused(|s| s.deposit("2027-03-06", &[cash(second)]));
    assert!(error.to_string().contains("month is closed"), "{error}");
    let error = s.refused(|s| s.cancel(id));
    assert!(error.to_string().contains("month is closed"), "{error}");
    // March collections can be deposited in April.
    s.deposit("2027-04-01", &[cash(second)]).unwrap();
}

#[test]
fn a_deposit_needs_the_opening_balances_first() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "cash", "10").unwrap();
    let rcd = s.rcd("2027-03-02");
    let error = s.refused(|s| s.deposit("2027-03-02", &[cash(rcd)]));
    assert!(error.to_string().contains("opening balances"), "{error}");
}

#[test]
fn a_cancelled_deposit_frees_its_collections_and_stays_readable() {
    let mut s = setup();
    let (first, _) = s.two_rcds();
    let before = s.waiting();
    let id = s
        .deposit("2027-03-06", &[cash(first), check(first)])
        .unwrap();
    let error = s.refused(|s| cancel_deposit(&mut s.db, &s.treasurer, id, "  ", s.now));
    assert!(error.to_string().contains("reason"), "{error}");
    s.cancel(id).unwrap();
    assert_eq!(s.last_audit().0, "deposits.cancel");
    assert_eq!(s.waiting(), before);
    let (deposit, items) = get_deposit(s.db.connection(), id).unwrap();
    assert_eq!(items.len(), 2);
    assert!(!deposit.can_cancel);
    assert_eq!(deposit.total, Money::from_centavos(15_015));
    s.refused(|s| s.cancel(id));
    // Deposited again, in another account.
    s.bank = s.new_bank("88").unwrap();
    let again = s.deposit("2027-03-06", &[cash(first)]).unwrap();
    let page = list_deposits(s.db.connection(), 9).unwrap();
    assert_eq!((page.page, page.total), (1, 2));
    assert_eq!(page.deposits[0].id, again);
    assert_eq!(page.deposits[0].account, "Synthetic Bank 88");
    assert!(s.chain_is_intact());
}

#[test]
fn sqlite_itself_refuses_to_alter_a_deposit() {
    let mut s = setup();
    let (first, second) = s.two_rcds();
    let id = s.deposit("2027-03-06", &[cash(first)]).unwrap();
    s.new_bank("88").unwrap();
    for column in [
        "deposit_date = '2027-03-07'",
        "period_id = 1",
        "bank_account_id = 2",
        "reference = 'x'",
        "item_count = 2",
        "total_centavos = 1",
        "created_by_user_id = 1",
        "created_at = 'x'",
    ] {
        s.sqlite_refuses(
            &format!(
                "UPDATE deposits SET {column}, status = 'cancelled', status_reason = 'x', \
                 status_at = 'x', status_by_user_id = 1"
            ),
            "cannot be changed",
        );
    }
    s.sqlite_refuses("DELETE FROM deposits", "cannot be deleted");
    s.sqlite_refuses("DELETE FROM deposit_items", "cannot be deleted");
    s.sqlite_refuses(
        "UPDATE deposit_items SET amount_centavos = 1",
        "cannot be changed",
    );
    let item = |deposit: i64, rcd: i64, form: &str, amount: i64| {
        format!(
            "INSERT INTO deposit_items (deposit_id, rcd_id, form, amount_centavos) \
             VALUES ({deposit}, {rcd}, '{form}', {amount})"
        )
    };
    s.sqlite_refuses(&item(id, second, "cash", 20_020), "deposit is complete");

    // An open-ended deposit made with SQL still can't take the same money
    // twice, part of an RCD, or an RCD that ended later.
    let period = s.period("2027-03-01");
    let insert = |date: &str| {
        s.db.connection()
            .execute(
                &format!(
                    "INSERT INTO deposits (deposit_date, period_id, bank_account_id, reference, \
                     item_count, total_centavos, status, created_by_user_id, created_at) \
                     VALUES ('{date}', {period}, 1, 'x', 5, 999999, 'posted', 1, 'x')"
                ),
                [],
            )
            .unwrap();
        s.db.connection().last_insert_rowid()
    };
    let later = insert("2027-03-10");
    let early = insert("2027-03-04");
    s.sqlite_refuses(
        &item(later, first, "cash", 10_010),
        "already in a posted deposit",
    );
    s.sqlite_refuses(&item(later, second, "cash", 20_019), "does not match");
    s.sqlite_refuses(&item(later, second, "check", 1), "does not match");
    s.sqlite_refuses(&item(early, second, "cash", 20_020), "does not match");
    s.cancel(id).unwrap();
    s.sqlite_refuses(
        "UPDATE deposits SET status_reason = 'y' WHERE id = 1",
        "cannot be changed",
    );
    s.sqlite_refuses(&item(id, second, "cash", 20_020), "deposit is complete");
}

// ----- The RCD (M3-04) ---------------------------------------------------------

#[test]
fn a_deposited_rcd_is_locked_until_its_deposit_is_cancelled() {
    for source in [cash, check] {
        let mut s = setup();
        s.start("2027-03-01");
        s.receipt("51", "2027-03-02", "cash", "10").unwrap();
        s.receipt("52", "2027-03-02", "check", "20").unwrap();
        let rcd = s.rcd("2027-03-02");
        let report = get_rcd(s.db.connection(), rcd).unwrap().1;
        let id = s.deposit("2027-03-03", &[source(rcd)]).unwrap();
        let summary = get_rcd(s.db.connection(), rcd).unwrap().0;
        assert!(summary.is_deposited && !summary.can_cancel);
        let error = s.refused(|s| s.cancel_rcd(rcd));
        assert!(error.to_string().contains("Cancel its deposit"), "{error}");
        s.sqlite_refuses(
            "UPDATE rcds SET status = 'cancelled', status_reason = 'x', status_at = 'x', \
             status_by_user_id = 1",
            "in a posted deposit",
        );
        // Depositing never changes the report itself.
        assert_eq!(get_rcd(s.db.connection(), rcd).unwrap().1, report);
        s.cancel(id).unwrap();
        s.cancel_rcd(rcd).unwrap();
        assert!(s.waiting().is_empty());
        // Nothing of a cancelled RCD can be deposited.
        s.refused(|s| s.deposit("2027-03-03", &[source(rcd)]));
        assert!(s.chain_is_intact());
    }
}

#[test]
fn an_rcd_lists_its_own_share_of_each_posted_deposit() {
    let mut s = setup();
    let (first, second) = s.two_rcds();
    let list = |s: &Setup, rcd| -> Vec<(i64, i64)> {
        deposits_of_rcd(s.db.connection(), rcd)
            .unwrap()
            .iter()
            .map(|(deposit, amount)| (deposit.id, amount.centavos()))
            .collect()
    };
    assert!(list(&s, first).is_empty());
    let checks = s.deposit("2027-03-07", &[check(first)]).unwrap();
    let both = s
        .deposit("2027-03-06", &[cash(first), cash(second)])
        .unwrap();
    assert_eq!(list(&s, first), [(both, 10_010), (checks, 5_005)]);
    assert_eq!(list(&s, second), [(both, 20_020)]);
    s.cancel(both).unwrap();
    assert_eq!(list(&s, first), [(checks, 5_005)]);
}

// ----- Who, and all or nothing ---------------------------------------------------

#[test]
fn the_administrator_cannot_change_any_of_it() {
    let mut s = setup();
    let (admin, now, bank) = (s.admin, s.now, s.bank);
    let (first, second) = s.two_rcds();
    let id = s.deposit("2027-03-06", &[cash(first)]).unwrap();
    let opening = s.opening("2027-02-01", &[], "0");
    let details = s.details("2027-03-06", &[cash(second)]);
    let other = bank_details("99");
    let errors = [
        s.refused(|s| create_bank_account(&mut s.db, &admin, &other, now)),
        s.refused(|s| update_bank_account(&mut s.db, &admin, bank, &other, now)),
        s.refused(|s| set_bank_account_active(&mut s.db, &admin, bank, false, now)),
        s.refused(|s| save_opening_balances(&mut s.db, &admin, &opening, now)),
        s.refused(|s| post_deposit(&mut s.db, &admin, &details, now)),
        s.refused(|s| cancel_deposit(&mut s.db, &admin, id, "x", now)),
    ];
    for error in errors {
        assert!(matches!(error, StorageError::PermissionDenied));
    }
}

#[test]
fn a_failed_save_leaves_nothing_behind() {
    let mut s = setup();
    let (first, second) = s.two_rcds();
    // Each fails at its last step, after its other rows were written.
    s.db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_late BEFORE INSERT ON main.deposit_items \
             WHEN (SELECT count(*) FROM deposit_items) = 1 \
             BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END; \
             CREATE TEMP TRIGGER fail_bank BEFORE UPDATE ON main.bank_accounts \
             BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END",
        )
        .unwrap();
    s.refused(|s| s.deposit("2027-03-06", &[cash(first), cash(second)]));
    let opening = s.opening("2027-02-01", &[line("Old", "cash", "5")], "7");
    s.refused(|s| s.save(&opening));
    s.db.connection()
        .execute_batch("DROP TRIGGER fail_late; DROP TRIGGER fail_bank")
        .unwrap();
    s.deposit("2027-03-06", &[cash(first), cash(second)])
        .unwrap();
    s.save(&opening).unwrap();
    assert!(s.chain_is_intact());
}

#[test]
fn a_broken_audit_chain_refuses_every_change() {
    let mut s = setup();
    let (treasurer, now, bank) = (s.treasurer, s.now, s.bank);
    let (first, second) = s.two_rcds();
    let id = s.deposit("2027-03-06", &[cash(first)]).unwrap();
    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!s.chain_is_intact());
    let opening = s.opening("2027-02-01", &[], "0");
    for error in [
        s.refused(|s| s.new_bank("99")),
        s.refused(|s| set_bank_account_active(&mut s.db, &treasurer, bank, false, now)),
        s.refused(|s| s.save(&opening)),
        s.refused(|s| s.deposit("2027-03-06", &[cash(second)])),
        s.refused(|s| s.cancel(id)),
    ] {
        assert!(matches!(error, StorageError::AuditChainBroken), "{error}");
    }
}
