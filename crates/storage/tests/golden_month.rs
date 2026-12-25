//! The synthetic golden month (M2-07): the events in
//! `tests/fixtures/golden-month/events.txt` go through the real services,
//! and every RCD total and booklet balance must match `expected.txt`, which
//! was worked out by hand. Temporary folders, in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::rcd::{NumberRange, range_count};
use treasurer_core::receipts::{BookletDetails, ReceiptDetails, ReceiptLineDetails};
use treasurer_core::{BarangayDetails, Money, Role, Signatories};
use treasurer_storage::accounts::load_account_seed;
use treasurer_storage::booklets::{create_booklet, list_booklets};
use treasurer_storage::fiscal_years::create_fiscal_year;
use treasurer_storage::funds::load_fund_template;
use treasurer_storage::profile::{save_barangay_details, save_signatories};
use treasurer_storage::rcds::{RcdBooklet, cancel_rcd, get_rcd, list_rcds, post_rcd, unreported};
use treasurer_storage::receipts::{
    UnusedReceipt, cancel_receipt, cancel_unused_receipt, correct_receipt, post_receipt,
};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser, SAFETY_COPY_FOLDER,
};

const EVENTS: &str = include_str!("../../../tests/fixtures/golden-month/events.txt");
const EXPECTED: &str = include_str!("../../../tests/fixtures/golden-month/expected.txt");

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-pass-1";

struct Month {
    _dir: TempDir,
    db: Database,
    treasurer: Actor,
    now: DateTime<Utc>,
    /// Booklet ids by first number, as events.txt names them.
    booklets: HashMap<String, i64>,
    /// The entry in effect for each booklet and number.
    receipts: HashMap<(String, String), i64>,
    /// RCD ids by number.
    rcds: HashMap<String, i64>,
}

fn setup() -> Month {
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
    let now = "2027-03-31T08:00:00Z".parse().unwrap();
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
    create_fiscal_year(&mut db, &treasurer, 2027, now).unwrap();
    load_fund_template(&mut db, &treasurer, now).unwrap();
    load_account_seed(&mut db, &treasurer, now).unwrap();
    Month {
        _dir: dir,
        db,
        treasurer,
        now,
        booklets: HashMap::new(),
        receipts: HashMap::new(),
        rcds: HashMap::new(),
    }
}

/// The lines of a fixture file without comments, each split into trimmed
/// fields.
fn records(text: &str) -> Vec<Vec<&str>> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split('|').map(str::trim).collect())
        .collect()
}

impl Month {
    fn count(&self, sql: &str) -> i64 {
        self.db
            .connection()
            .query_row(sql, [], |r| r.get(0))
            .unwrap()
    }

    fn details(&self, fields: &[&str]) -> ReceiptDetails {
        let [booklet, number, date, payor, payment, lines] = fields else {
            panic!("a receipt has 6 fields: {fields:?}");
        };
        let payment: Vec<&str> = payment.split(',').map(str::trim).collect();
        let part = |index: usize| payment.get(index).copied().unwrap_or_default().to_owned();
        ReceiptDetails {
            booklet_id: self.booklets[*booklet],
            number: (*number).into(),
            date: (*date).into(),
            payor: (*payor).into(),
            payment_mode: part(0),
            check_bank: part(1),
            check_number: part(2),
            check_date: part(3),
            lines: lines
                .split(';')
                .map(|line| {
                    let words: Vec<&str> = line.split_whitespace().collect();
                    let [account, fund, amount] = words[..] else {
                        panic!("a line is an account, a fund and an amount: {line}");
                    };
                    let id = |table, code| {
                        self.count(&format!("SELECT id FROM {table} WHERE code = '{code}'"))
                    };
                    ReceiptLineDetails {
                        account_id: id("accounts", account),
                        fund_id: id("funds", fund),
                        amount: amount.into(),
                    }
                })
                .collect(),
        }
    }

    fn run(&mut self, event: &[&str]) {
        let (treasurer, now) = (self.treasurer, self.now);
        let key = |booklet: &str, number: &str| (booklet.to_owned(), number.to_owned());
        match *event {
            ["booklet", series, first, last, received_on] => {
                let details = BookletDetails {
                    series: series.into(),
                    first: first.into(),
                    last: last.into(),
                    next: String::new(),
                    received_on: received_on.into(),
                };
                let id = create_booklet(&mut self.db, &treasurer, &details, now).unwrap();
                self.booklets.insert(first.into(), id);
            }
            ["receipt", booklet, number, ..] => {
                let details = self.details(&event[1..]);
                let id = post_receipt(&mut self.db, &treasurer, &details, true, now).unwrap();
                self.receipts.insert(key(booklet, number), id);
            }
            ["correct", booklet, number, .., reason] => {
                let details = self.details(&event[1..event.len() - 1]);
                let old = self.receipts[&key(booklet, number)];
                let id =
                    correct_receipt(&mut self.db, &treasurer, old, &details, reason, false, now)
                        .unwrap();
                self.receipts.insert(key(booklet, number), id);
            }
            ["cancel", booklet, number, reason] => {
                let id = self.receipts[&key(booklet, number)];
                cancel_receipt(&mut self.db, &treasurer, id, reason, now).unwrap();
            }
            ["unused", booklet, number, date, reason] => {
                let unused = UnusedReceipt {
                    booklet_id: self.booklets[booklet],
                    number: number.into(),
                    date: date.into(),
                    reason: reason.into(),
                    allow_skipped: false,
                };
                cancel_unused_receipt(&mut self.db, &treasurer, &unused, now).unwrap();
            }
            ["rcd", to] => {
                let id = post_rcd(&mut self.db, &treasurer, to, now).unwrap();
                let number = get_rcd(self.db.connection(), id).unwrap().0.number;
                self.rcds.insert(number, id);
            }
            ["cancel-rcd", number, reason] => {
                cancel_rcd(&mut self.db, &treasurer, self.rcds[number], reason, now).unwrap();
            }
            _ => panic!("unknown event: {event:?}"),
        }
    }

    /// What the app reports, in the format of expected.txt.
    fn results(&self) -> Vec<String> {
        let c = self.db.connection();
        let mut rcds = list_rcds(c, 1).unwrap().rcds;
        rcds.reverse();
        let mut lines = Vec::new();
        let zero = Money::from_centavos(0);
        let (mut cash, mut check, mut total) = (zero, zero, zero);
        let mut funds: BTreeMap<String, Money> = BTreeMap::new();
        for rcd in rcds {
            let report = get_rcd(c, rcd.id).unwrap().1;
            let totals = &report.totals;
            lines.push(format!(
                "rcd|{}|{}|{}|{}|{}|{}|{}|{}",
                rcd.number,
                if rcd.is_cancelled {
                    "cancelled"
                } else {
                    "posted"
                },
                report.from,
                report.to,
                report.receipts.len(),
                totals.cash,
                totals.check,
                totals.total
            ));
            for (kind, list) in [("fund", &totals.funds), ("account", &totals.accounts)] {
                lines.extend(
                    list.iter()
                        .map(|t| format!("{kind}|{}|{}", t.code, t.amount)),
                );
            }
            lines.extend(report.booklets.iter().map(booklet_line));
            if !rcd.is_cancelled {
                cash = cash.checked_add(totals.cash).unwrap();
                check = check.checked_add(totals.check).unwrap();
                total = total.checked_add(totals.total).unwrap();
                for fund in &totals.funds {
                    let sum = funds.entry(fund.code.clone()).or_insert(zero);
                    *sum = sum.checked_add(fund.amount).unwrap();
                }
            }
        }
        lines.push(format!("month|{cash}|{check}|{total}"));
        lines.extend(
            funds
                .iter()
                .map(|(code, amount)| format!("month-fund|{code}|{amount}")),
        );
        lines
    }
}

fn booklet_line(booklet: &RcdBooklet) -> String {
    let part = |range: Option<NumberRange>| match range {
        None => "0".to_owned(),
        Some(_) => format!("{}: {}", range_count(range), booklet.show(range)),
    };
    let b = &booklet.balance;
    format!(
        "booklet|{}|{}|{}|{}",
        part(b.beginning()),
        part(b.received()),
        part(b.issued()),
        part(b.ending())
    )
}

#[test]
fn the_golden_month_matches_the_totals_worked_out_by_hand() {
    let mut month = setup();
    for event in records(EVENTS) {
        month.run(&event);
    }
    let expected: Vec<String> = records(EXPECTED)
        .iter()
        .map(|fields| fields.join("|"))
        .collect();
    assert_eq!(month.results(), expected);

    // Every number is accounted for, and everything is reported once.
    let booklets = list_booklets(month.db.connection()).unwrap();
    assert!(booklets.iter().all(|b| b.numbers.missing.is_empty()));
    assert_eq!(unreported(month.db.connection(), month.now).unwrap(), None);
    // The receipts themselves add up to the month's total: ₱1,254,693.57.
    assert_eq!(
        month.count("SELECT sum(total_centavos) FROM official_receipts WHERE status = 'posted'"),
        125_469_357
    );
    assert!(month.db.verify_audit_chain().unwrap().status().is_intact());
}
