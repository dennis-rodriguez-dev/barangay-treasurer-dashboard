//! The Report of Collections and Deposits (M2-05, decision 0016): what an
//! RCD takes, its totals and balances, what blocks it, cancelling, late
//! receipts, and what the database itself refuses. Synthetic data,
//! temporary folders, in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::rcd::range_count;
use treasurer_core::receipts::{BookletDetails, ReceiptDetails, ReceiptLineDetails};
use treasurer_core::{BarangayDetails, Role, SettingKey, Signatories};
use treasurer_storage::accounts::load_account_seed;
use treasurer_storage::booklets::{create_booklet, update_booklet};
use treasurer_storage::fiscal_years::create_fiscal_year;
use treasurer_storage::funds::load_fund_template;
use treasurer_storage::profile::{save_barangay_details, save_signatories};
use treasurer_storage::rcds::{
    RcdPreview, RcdReport, cancel_rcd, get_rcd, list_rcds, post_rcd, preview_rcd, unreported,
};
use treasurer_storage::receipts::{
    UnusedReceipt, cancel_receipt, cancel_unused_receipt, correct_receipt, post_receipt,
};
use treasurer_storage::settings::save_settings;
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
    /// 0000051 to 0000060, received 1 March 2027.
    booklet: i64,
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
    };
    s.profile("Barangay Synthetic");
    s.treasurer_name("Tess Treasurer");
    s.booklet = s.new_booklet("", "0000051", "0000060", "2027-03-01");
    s
}

impl Setup {
    fn profile(&mut self, name: &str) {
        let details = BarangayDetails {
            barangay_name: name.into(),
            municipality: "Synthetic Town".into(),
            province: "Synthetic Province".into(),
            region: "Synthetic Region".into(),
            ..BarangayDetails::default()
        };
        save_barangay_details(&mut self.db, &self.admin, &details, self.now).unwrap();
    }

    fn treasurer_name(&mut self, name: &str) {
        let names = Signatories {
            treasurer_name: name.into(),
            ..Signatories::default()
        };
        save_signatories(&mut self.db, &self.admin, &names, self.now).unwrap();
    }

    fn new_booklet(&mut self, series: &str, first: &str, last: &str, received_on: &str) -> i64 {
        let details = BookletDetails {
            series: series.into(),
            first: first.into(),
            last: last.into(),
            next: String::new(),
            received_on: received_on.into(),
        };
        create_booklet(&mut self.db, &self.treasurer, &details, self.now).unwrap()
    }

    fn count(&self, sql: &str) -> i64 {
        self.db
            .connection()
            .query_row(sql, [], |r| r.get(0))
            .unwrap()
    }

    fn line(&self, account: &str, fund: &str, amount: &str) -> ReceiptLineDetails {
        ReceiptLineDetails {
            account_id: self.count(&format!("SELECT id FROM accounts WHERE code = '{account}'")),
            fund_id: self.count(&format!("SELECT id FROM funds WHERE code = '{fund}'")),
            amount: amount.into(),
        }
    }

    /// A cash receipt with one clearance line in the General Fund.
    fn cash(&self, number: &str, date: &str, amount: &str) -> ReceiptDetails {
        ReceiptDetails {
            booklet_id: self.booklet,
            number: number.into(),
            date: date.into(),
            payor: "Synthetic Payor".into(),
            payment_mode: "cash".into(),
            lines: vec![self.line("4-02-010", "GF", amount)],
            ..ReceiptDetails::default()
        }
    }

    fn try_receipt(&mut self, details: &ReceiptDetails) -> StorageResult<i64> {
        post_receipt(&mut self.db, &self.treasurer, details, true, self.now)
    }

    fn receipt(&mut self, number: &str, date: &str, amount: &str) -> i64 {
        let details = self.cash(number, date, amount);
        self.try_receipt(&details).unwrap()
    }

    fn void(&mut self, id: i64) -> StorageResult<()> {
        cancel_receipt(&mut self.db, &self.treasurer, id, "Void", self.now)
    }

    fn unused(&mut self, number: &str, date: &str) -> StorageResult<i64> {
        let unused = UnusedReceipt {
            booklet_id: self.booklet,
            number: number.into(),
            date: date.into(),
            reason: "Torn form".into(),
            allow_skipped: false,
        };
        cancel_unused_receipt(&mut self.db, &self.treasurer, &unused, self.now)
    }

    fn preview(&self, to: &str) -> StorageResult<RcdPreview> {
        preview_rcd(self.db.connection(), to, self.now)
    }

    fn post(&mut self, to: &str) -> StorageResult<i64> {
        post_rcd(&mut self.db, &self.treasurer, to, self.now)
    }

    fn cancel(&mut self, id: i64) -> StorageResult<()> {
        cancel_rcd(&mut self.db, &self.treasurer, id, "Wrong date", self.now)
    }

    fn report(&self, id: i64) -> RcdReport {
        get_rcd(self.db.connection(), id).unwrap().1
    }

    fn number(&self, id: i64) -> String {
        get_rcd(self.db.connection(), id).unwrap().0.number
    }

    /// Runs `change`, expects a refusal, and checks nothing was written.
    fn refused<T: std::fmt::Debug>(
        &mut self,
        change: impl FnOnce(&mut Self) -> StorageResult<T>,
    ) -> StorageError {
        let rows = |s: &Self| {
            [
                "rcds",
                "rcds WHERE status = 'posted'",
                "rcd_receipts",
                "rcd_totals",
                "rcd_booklets",
                "official_receipts",
                "official_receipts WHERE status = 'posted'",
                "audit_log",
            ]
            .map(|table| s.count(&format!("SELECT count(*) FROM {table}")))
        };
        let before = rows(self);
        let error = change(self).unwrap_err();
        assert_eq!(rows(self), before, "{error}");
        error
    }

    fn chain_is_intact(&mut self) -> bool {
        self.db.verify_audit_chain().unwrap().status().is_intact()
    }
}

fn numbers(report: &RcdReport) -> Vec<&str> {
    report.receipts.iter().map(|r| r.number.as_str()).collect()
}

// ----- Contents and totals -----------------------------------------------------

#[test]
fn an_rcd_takes_every_unreported_receipt_up_to_its_date_and_adds_up() {
    let mut s = setup();
    let mut split = s.cash("51", "2027-03-02", "100.10");
    split.lines.push(s.line("4-02-020", "SK", "0.20"));
    s.try_receipt(&split).unwrap();
    let check = ReceiptDetails {
        payment_mode: "check".into(),
        check_bank: "Synthetic Bank".into(),
        check_number: "0001".into(),
        check_date: "2027-03-02".into(),
        ..s.cash("52", "2027-03-02", "1,000.05")
    };
    s.try_receipt(&check).unwrap();
    let void = s.receipt("53", "2027-03-03", "777");
    s.void(void).unwrap();
    s.unused("54", "2027-03-03").unwrap();
    // Corrected: only the corrected entry counts.
    let wrong = s.receipt("55", "2027-03-04", "5");
    let right = s.cash("55", "2027-03-04", "50");
    let (treasurer, now) = (s.treasurer, s.now);
    correct_receipt(&mut s.db, &treasurer, wrong, &right, "Typing", false, now).unwrap();
    s.receipt("56", "2027-03-05", "9");

    let preview = s.preview("2027-03-04").unwrap();
    assert_eq!(preview.blocked, Vec::<String>::new());
    let id = s.post("2027-03-04").unwrap();
    let report = s.report(id);
    assert_eq!(report, preview.report, "what is stored is what was shown");

    assert_eq!(
        (report.from.as_str(), report.to.as_str()),
        ("2027-03-02", "2027-03-04")
    );
    assert_eq!(
        numbers(&report),
        ["0000051", "0000052", "0000053", "0000054", "0000055"]
    );
    let t = &report.totals;
    assert_eq!(t.cash.centavos(), 10_010 + 20 + 5_000);
    assert_eq!(t.check.centavos(), 100_005);
    assert_eq!(t.total.centavos(), 115_035);
    let sum = |list: Vec<i64>| list.iter().sum::<i64>();
    for parts in [
        sum(report
            .receipts
            .iter()
            .map(|r| r.amount.centavos())
            .collect()),
        sum(t.funds.iter().map(|f| f.amount.centavos()).collect()),
        sum(t.accounts.iter().map(|a| a.amount.centavos()).collect()),
    ] {
        assert_eq!(parts, t.total.centavos());
    }
    let funds: Vec<_> = t
        .funds
        .iter()
        .map(|f| (f.code.as_str(), f.amount.centavos()))
        .collect();
    assert_eq!(funds, [("GF", 115_015), ("SK", 20)]);
    for index in [2, 3] {
        let receipt = &report.receipts[index];
        assert!(receipt.is_cancelled && receipt.nature == "Cancelled");
        assert_eq!(receipt.amount.centavos(), 0);
    }

    let (action, user, after): (String, i64, String) =
        s.db.connection()
            .query_row(
                "SELECT action, user_id, after_json FROM audit_log ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
    assert_eq!((action.as_str(), user), ("rcds.post", s.treasurer.user_id));
    assert!(after.contains("\"total_centavos\":115035"), "{after}");
    assert!(after.contains("0000053"), "{after}");

    // The next RCD takes only what is left.
    let id = s.post("2027-03-31").unwrap();
    assert_eq!(numbers(&s.report(id)), ["0000056"]);
    assert_eq!(unreported(s.db.connection(), s.now).unwrap(), None);
    assert!(matches!(
        s.refused(|s| s.post("2027-03-31")),
        StorageError::NothingToReport
    ));
    assert_eq!(
        s.count(
            "SELECT count(*) FROM (SELECT receipt_id FROM rcd_receipts GROUP BY receipt_id \
             HAVING count(*) > 1)"
        ),
        0
    );
    assert!(s.chain_is_intact());
}

#[test]
fn an_rcd_of_cancelled_receipts_only_is_allowed() {
    let mut s = setup();
    s.unused("51", "2027-03-02").unwrap();
    let id = s.post("2027-03-02").unwrap();
    let report = s.report(id);
    assert_eq!(report.totals.total.centavos(), 0);
    assert_eq!(report.receipts.len(), 1);
    assert!(report.totals.funds.is_empty());
}

#[test]
fn an_earlier_month_is_reported_first_and_the_future_is_refused() {
    let mut s = setup();
    s.receipt("51", "2027-03-30", "50");
    s.receipt("52", "2027-04-02", "50");
    let start = unreported(s.db.connection(), s.now).unwrap().unwrap();
    assert_eq!(start.count, 2);
    assert_eq!(start.latest.to_string(), "2027-03-31");
    for (to, reason) in [
        ("2027-04-02", "one month only"),
        ("2027-04-21", "future"),
        ("2027-03-29", "no unreported receipt"),
        ("31/03/2027", "date"),
    ] {
        let error = s.refused(|s| s.post(to)).to_string();
        assert!(error.contains(reason), "{to}: {error}");
    }
    let march = s.post("2027-03-31").unwrap();
    let april = s.post("2027-04-02").unwrap();
    assert_eq!(numbers(&s.report(march)), ["0000051"]);
    assert_eq!(numbers(&s.report(april)), ["0000052"]);
    // {MM} is the month of the receipts, not the month of posting.
    assert_eq!(s.number(march), "2027-03-0001");
    assert_eq!(s.number(april), "2027-04-0002");
}

// ----- What blocks posting -----------------------------------------------------

#[test]
fn a_missing_number_blocks_only_when_it_is_before_what_is_reported() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    s.receipt("53", "2027-03-03", "50");
    // 52 is missing, but it comes after everything up to 2 March.
    assert_eq!(s.preview("2027-03-02").unwrap().blocked.len(), 0);
    let blocked = s.preview("2027-03-03").unwrap().blocked;
    assert_eq!(blocked.len(), 1);
    assert!(blocked[0].contains("0000052"), "{blocked:?}");
    let error = s.refused(|s| s.post("2027-03-03"));
    assert!(matches!(error, StorageError::RcdNotReady { .. }), "{error}");
    s.unused("52", "2027-03-02").unwrap();
    s.post("2027-03-03").unwrap();
}

#[test]
fn a_blank_profile_or_treasurer_name_and_a_closed_month_block_posting() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    let mut check = |sql: &str, undo: &str, reason: &str| {
        s.db.connection().execute_batch(sql).unwrap();
        let blocked = s.preview("2027-03-02").unwrap().blocked;
        assert_eq!(blocked.len(), 1, "{blocked:?}");
        assert!(blocked[0].contains(reason), "{blocked:?}");
        let error = s.refused(|s| s.post("2027-03-02"));
        assert!(error.to_string().contains(reason), "{error}");
        s.db.connection().execute_batch(undo).unwrap();
    };
    check(
        "UPDATE barangay_profile SET treasurer_name = ''",
        "UPDATE barangay_profile SET treasurer_name = 'Tess Treasurer'",
        "Treasurer's name",
    );
    check(
        "DROP TRIGGER accounting_periods_closed_by_closing; \
         UPDATE accounting_periods SET status = 'closed', closed_at = 'x' WHERE month = 3",
        "UPDATE accounting_periods SET status = 'open', closed_at = NULL WHERE month = 3",
        "closed",
    );
    check(
        "CREATE TEMP TABLE kept AS SELECT * FROM barangay_profile; DELETE FROM barangay_profile",
        "INSERT INTO barangay_profile SELECT * FROM kept; DROP TABLE kept",
        "barangay profile",
    );
    s.post("2027-03-02").unwrap();
}

// ----- Numbers and cancelling ----------------------------------------------------

#[test]
fn only_the_newest_rcd_is_cancelled_and_its_number_is_never_reused() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    s.receipt("52", "2027-03-03", "60");
    let first = s.post("2027-03-02").unwrap();
    let second = s.post("2027-03-03").unwrap();
    let before = s.report(second);
    let error = s.refused(|s| s.cancel(first));
    assert!(error.to_string().contains("newest"), "{error}");
    let (treasurer, now) = (s.treasurer, s.now);
    s.refused(|s| cancel_rcd(&mut s.db, &treasurer, second, "  ", now));
    assert!(matches!(
        s.refused(|s| s.cancel(99)),
        StorageError::RecordNotFound { .. }
    ));

    s.cancel(second).unwrap();
    let error = s.refused(|s| s.cancel(second));
    assert!(error.to_string().contains("already"), "{error}");
    assert_eq!(s.report(second), before, "the report stays readable");

    // Its receipt is unreported again and goes to a new number.
    let third = s.post("2027-03-03").unwrap();
    assert_eq!(numbers(&s.report(third)), ["0000052"]);
    assert_eq!(s.number(second), "2027-03-0002");
    assert_eq!(s.number(third), "2027-03-0003");
    assert_eq!(s.report(third).booklets, before.booklets);

    // After the newest is cancelled, the one before it is the newest.
    s.cancel(third).unwrap();
    s.cancel(first).unwrap();
    let list = list_rcds(s.db.connection(), 1).unwrap();
    assert_eq!((list.total, list.pages), (3, 1));
    assert!(list.rcds.iter().all(|r| r.is_cancelled && !r.can_cancel));
    assert_eq!(list.rcds[0].reason.as_deref(), Some("Wrong date"));
    assert_eq!(
        s.count("SELECT count(*) FROM audit_log WHERE action = 'rcds.cancel'"),
        3
    );
    assert!(s.chain_is_intact());
}

#[test]
fn an_rcd_of_a_closed_month_cannot_be_cancelled() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    let id = s.post("2027-03-02").unwrap();
    // Test set-up only: closing itself is tested in month_closing.rs.
    s.db.connection()
        .execute_batch(
            "DROP TRIGGER accounting_periods_closed_by_closing; \
             UPDATE accounting_periods SET status = 'closed', closed_at = 'x'",
        )
        .unwrap();
    let error = s.refused(|s| s.cancel(id));
    assert!(error.to_string().contains("closed"), "{error}");
}

#[test]
fn the_serial_restarts_each_year_and_a_number_clash_is_refused() {
    let mut s = setup();
    let (admin, treasurer) = (s.admin, s.treasurer);
    s.now = at("2028-01-10");
    let now = s.now;
    create_fiscal_year(&mut s.db, &treasurer, 2028, now).unwrap();
    s.receipt("51", "2027-12-29", "50");
    s.receipt("52", "2027-12-30", "50");
    s.receipt("53", "2028-01-03", "50");
    s.receipt("54", "2028-01-04", "50");
    let old = [s.post("2027-12-29").unwrap(), s.post("2027-12-31").unwrap()];
    let new = s.post("2028-01-03").unwrap();
    assert_eq!(s.number(old[0]), "2027-12-0001");
    assert_eq!(s.number(old[1]), "2027-12-0002");
    assert_eq!(s.number(new), "2028-01-0001");

    // A changed format can produce a number that already exists.
    save_settings(
        &mut s.db,
        &admin,
        &[(SettingKey::RcdNumberPattern, "RCD-{YYYY}-{SERIAL}")],
        now,
    )
    .unwrap();
    s.cancel(new).unwrap();
    let next = s.post("2028-01-03").unwrap();
    assert_eq!(s.number(next), "RCD-2028-0002");
    s.db.connection()
        .execute_batch(
            "INSERT INTO rcds (number, serial, fiscal_year_id, period_id, from_date, to_date, \
             receipt_count, cash_centavos, check_centavos, total_centavos, barangay_name, \
             municipality, province, treasurer_name, status, status_reason, status_at, \
             status_by_user_id, created_by_user_id, created_at) \
             SELECT 'RCD-2028-0003', 900, (SELECT id FROM fiscal_years WHERE year = 2027), \
             period_id, from_date, to_date, 1, 0, 0, 0, 'x', '', '', 'x', 'cancelled', 'x', 'x', \
             1, 1, 'x' FROM rcds LIMIT 1",
        )
        .unwrap();
    let error = s.refused(|s| s.post("2028-01-04"));
    assert!(
        matches!(&error, StorageError::RcdNumberTaken { number } if number == "RCD-2028-0003"),
        "{error}"
    );
}

// ----- Reported receipts ---------------------------------------------------------

#[test]
fn a_reported_receipt_is_fixed_until_its_rcd_is_cancelled() {
    let mut s = setup();
    let (treasurer, now) = (s.treasurer, s.now);
    let receipt = s.receipt("51", "2027-03-02", "50");
    let id = s.post("2027-03-02").unwrap();
    let error = s.refused(|s| s.void(receipt));
    assert!(
        matches!(&error, StorageError::ReceiptReported { rcd } if rcd == "2027-03-0001"),
        "{error}"
    );
    let right = s.cash("51", "2027-03-02", "60");
    let error = s
        .refused(|s| correct_receipt(&mut s.db, &treasurer, receipt, &right, "Typing", false, now));
    assert!(matches!(error, StorageError::ReceiptReported { .. }));
    s.cancel(id).unwrap();
    correct_receipt(&mut s.db, &treasurer, receipt, &right, "Typing", false, now).unwrap();
    let id = s.post("2027-03-02").unwrap();
    assert_eq!(s.report(id).totals.total.centavos(), 6_000);
}

#[test]
fn no_receipt_can_be_dated_behind_a_posted_rcd() {
    let mut s = setup();
    let (treasurer, now) = (s.treasurer, s.now);
    s.new_booklet("B", "0001", "0010", "2027-03-01");
    let other = s.booklet + 1;
    s.receipt("51", "2027-03-02", "50");
    let id = s.post("2027-03-05").unwrap();
    // A second booklet has no neighbour dates, so only the RCD refuses it.
    let late = ReceiptDetails {
        booklet_id: other,
        ..s.cash("1", "2027-03-04", "50")
    };
    let error = s.refused(|s| s.try_receipt(&late));
    assert!(error.to_string().contains("RCD 2027-03-0001"), "{error}");
    s.refused(|s| s.unused("52", "2027-03-04"));
    // Nor can a correction move one there.
    let same_day = s.receipt("52", "2027-03-05", "60");
    let moved = s.cash("52", "2027-03-04", "60");
    s.refused(|s| correct_receipt(&mut s.db, &treasurer, same_day, &moved, "Date", false, now));
    // The last day itself is allowed and goes to the next RCD.
    let next = s.post("2027-03-05").unwrap();
    assert_eq!(numbers(&s.report(next)), ["0000052"]);

    s.cancel(next).unwrap();
    s.cancel(id).unwrap();
    s.try_receipt(&late).unwrap();
    let id = s.post("2027-03-05").unwrap();
    assert_eq!(numbers(&s.report(id)), ["0000051", "0001 B", "0000052"]);
}

// ----- Accountability --------------------------------------------------------------

#[test]
fn booklet_balances_carry_from_one_rcd_to_the_next() {
    let mut s = setup();
    let shown = |report: &RcdReport| -> Vec<[String; 4]> {
        report
            .booklets
            .iter()
            .map(|b| {
                [
                    b.show(b.balance.beginning()),
                    b.show(b.balance.received()),
                    b.show(b.balance.issued()),
                    b.show(b.balance.ending()),
                ]
            })
            .collect()
    };
    let row = |cells: [&str; 4]| cells.map(str::to_owned);
    s.receipt("51", "2027-03-02", "50");
    s.unused("52", "2027-03-02").unwrap();
    // Received during the period, and one received only after it.
    s.new_booklet("B", "01", "02", "2027-03-03");
    s.new_booklet("C", "01", "05", "2027-03-20");
    s.receipt("53", "2027-03-05", "50");
    let first = s.post("2027-03-05").unwrap();
    assert_eq!(
        shown(&s.report(first)),
        [
            row([
                "0000051 to 0000060",
                "",
                "0000051 to 0000053",
                "0000054 to 0000060"
            ]),
            row(["", "01 B to 02 B", "", "01 B to 02 B"]),
        ]
    );

    // Finish booklet B, use one of the first, and receive D on the last day
    // the first RCD already covered.
    for number in ["1", "2"] {
        let details = ReceiptDetails {
            booklet_id: s.booklet + 1,
            ..s.cash(number, "2027-03-20", "10")
        };
        s.try_receipt(&details).unwrap();
    }
    s.receipt("54", "2027-03-20", "50");
    s.new_booklet("D", "7", "7", "2027-03-05");
    let second = s.post("2027-03-20").unwrap();
    assert_eq!(
        shown(&s.report(second)),
        [
            row(["0000054 to 0000060", "", "0000054", "0000055 to 0000060"]),
            row(["01 B to 02 B", "", "01 B to 02 B", ""]),
            row(["", "7 D", "", "7 D"]),
            row(["", "01 C to 05 C", "", "01 C to 05 C"]),
        ]
    );

    // A finished booklet is left out, and every ending balance is the next
    // beginning balance.
    s.receipt("55", "2027-03-21", "50");
    let third = s.post("2027-03-21").unwrap();
    let (second, third) = (s.report(second), s.report(third));
    let endings: Vec<_> = second
        .booklets
        .iter()
        .filter_map(|b| b.balance.ending())
        .collect();
    let beginnings: Vec<_> = third
        .booklets
        .iter()
        .filter_map(|b| b.balance.beginning())
        .collect();
    assert_eq!(endings, beginnings);
    for b in second.booklets.iter().chain(&third.booklets) {
        assert_eq!(
            range_count(b.balance.beginning()) + range_count(b.balance.received()),
            range_count(b.balance.issued()) + range_count(b.balance.ending())
        );
    }
}

#[test]
fn a_booklet_on_hand_before_the_first_rcd_is_a_beginning_balance() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    let report = s.preview("2027-03-02").unwrap().report;
    assert_eq!(report.booklets[0].balance.beginning(), Some((51, 60)));
    // A booklet listed in a posted RCD can't be edited, even unused.
    let unused = s.new_booklet("B", "01", "05", "2027-03-01");
    let edit = BookletDetails {
        series: "B".into(),
        first: "01".into(),
        last: "09".into(),
        next: String::new(),
        received_on: "2027-03-01".into(),
    };
    let id = s.post("2027-03-02").unwrap();
    let (treasurer, now) = (s.treasurer, s.now);
    s.refused(|s| update_booklet(&mut s.db, &treasurer, unused, &edit, now));
    s.cancel(id).unwrap();
    update_booklet(&mut s.db, &treasurer, unused, &edit, now).unwrap();
}

// ----- What never changes --------------------------------------------------------

#[test]
fn renaming_anything_later_never_changes_a_posted_rcd() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    let id = s.post("2027-03-02").unwrap();
    let before = s.report(id);
    s.db.connection()
        .execute_batch(
            "UPDATE funds SET name = 'Renamed ' || id; \
             UPDATE accounts SET title = 'Renamed ' || id;",
        )
        .unwrap();
    s.profile("Barangay Renamed");
    s.treasurer_name("Someone Else");
    assert_eq!(s.report(id), before);
    s.receipt("52", "2027-03-03", "50");
    let next = s.preview("2027-03-03").unwrap().report;
    assert_eq!(next.treasurer_name, "Someone Else");
    assert!(next.receipts[0].nature.contains("Renamed"));
}

#[test]
fn sqlite_itself_refuses_to_alter_a_posted_rcd_or_its_receipts() {
    let mut s = setup();
    let receipt = s.receipt("51", "2027-03-02", "50");
    s.receipt("52", "2027-03-03", "50");
    let first = s.post("2027-03-02").unwrap();
    let id = s.post("2027-03-03").unwrap();
    let cancelled = "status = 'cancelled', status_reason = 'x', status_at = 'x', \
                     status_by_user_id = 1";
    for sql in [
        format!("UPDATE rcds SET total_centavos = 1, cash_centavos = 1 WHERE id = {id}"),
        format!("UPDATE rcds SET treasurer_name = 'Other' WHERE id = {id}"),
        format!("UPDATE rcds SET {cancelled}, number = 'Other' WHERE id = {id}"),
        // Not the newest.
        format!("UPDATE rcds SET {cancelled} WHERE id = {first}"),
        "DELETE FROM rcds".to_owned(),
        "UPDATE rcd_receipts SET nature = 'x'".to_owned(),
        "DELETE FROM rcd_receipts".to_owned(),
        "UPDATE rcd_totals SET name = 'x'".to_owned(),
        "DELETE FROM rcd_totals".to_owned(),
        "UPDATE rcd_booklets SET series = 'x'".to_owned(),
        "DELETE FROM rcd_booklets".to_owned(),
        // The receipt in two posted RCDs, or added to a complete one.
        format!("INSERT INTO rcd_receipts VALUES ({id}, {receipt}, 'x', 0, 0)"),
        format!("INSERT INTO rcd_totals VALUES ({id}, 'fund', 'XX', 'x', 1)"),
        // Cancelling or replacing a reported receipt.
        format!("UPDATE official_receipts SET {cancelled} WHERE id = {receipt}"),
        "UPDATE or_booklets SET last_number = 99".to_owned(),
        // A receipt behind the newest RCD.
        format!(
            "INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
             total_centavos, status, status_reason, status_at, status_by_user_id, \
             created_by_user_id, created_at) \
             SELECT booklet_id, 53, receipt_date, period_id, 0, 'cancelled', 'x', 'x', 1, 1, 'x' \
             FROM official_receipts WHERE id = {receipt}"
        ),
    ] {
        assert!(s.db.connection().execute(&sql, []).is_err(), "{sql}");
    }
    s.cancel(id).unwrap();
    for sql in [
        format!(
            "UPDATE rcds SET status = 'posted', status_reason = NULL, status_at = NULL, \
             status_by_user_id = NULL WHERE id = {id}"
        ),
        format!("UPDATE rcds SET status_reason = 'y' WHERE id = {id}"),
    ] {
        assert!(s.db.connection().execute(&sql, []).is_err(), "{sql}");
    }
}

// ----- Who, and all or nothing ---------------------------------------------------

#[test]
fn the_administrator_cannot_post_or_cancel_an_rcd() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    let (admin, now) = (s.admin, s.now);
    let error = s.refused(|s| post_rcd(&mut s.db, &admin, "2027-03-02", now));
    assert!(matches!(error, StorageError::PermissionDenied));
    let id = s.post("2027-03-02").unwrap();
    let error = s.refused(|s| cancel_rcd(&mut s.db, &admin, id, "x", now));
    assert!(matches!(error, StorageError::PermissionDenied));
}

#[test]
fn a_failed_post_leaves_nothing_behind() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    // Fails at the last step, after every other row was written.
    s.db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_late BEFORE INSERT ON main.rcd_booklets \
             BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END",
        )
        .unwrap();
    s.refused(|s| s.post("2027-03-02"));
    s.db.connection()
        .execute_batch("DROP TRIGGER fail_late")
        .unwrap();
    let id = s.post("2027-03-02").unwrap();
    assert_eq!(s.number(id), "2027-03-0001");
    assert!(s.chain_is_intact());
}

#[test]
fn a_broken_audit_chain_refuses_posting_and_cancelling() {
    let mut s = setup();
    s.receipt("51", "2027-03-02", "50");
    let id = s.post("2027-03-02").unwrap();
    s.receipt("52", "2027-03-03", "50");
    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!s.chain_is_intact());
    for error in [
        s.refused(|s| s.post("2027-03-03")),
        s.refused(|s| s.cancel(id)),
    ] {
        assert!(matches!(error, StorageError::AuditChainBroken), "{error}");
    }
}
