//! The synthetic golden month (M2-07, extended in M3-09 and M5-07): the events in
//! `tests/fixtures/golden-month/events.txt` go through the real services,
//! and every RCD total, booklet balance, cashbook line and statement figure must match `expected.txt`, which
//! was worked out by hand. Temporary folders, in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::bank_credits::BankCreditDetails;
use treasurer_core::budget::{BudgetItemDetails, FundingSource, Ordinance};
use treasurer_core::cashbook::Movement;
use treasurer_core::deposits::{
    BankAccountDetails, DepositDetails, DepositSource, OpeningLineDetails,
};
use treasurer_core::rcd::{NumberRange, range_count};
use treasurer_core::receipts::{BookletDetails, ReceiptDetails, ReceiptLineDetails};
use treasurer_core::{BarangayDetails, Money, Role, Signatories};
use treasurer_storage::accounts::load_account_seed;
use treasurer_storage::backup::create_backup;
use treasurer_storage::bank_accounts::create_bank_account;
use treasurer_storage::bank_credits::post_bank_credit;
use treasurer_storage::booklets::{create_booklet, list_booklets};
use treasurer_storage::budget::{
    post_budget, posted_items, save_budget_item, save_ordinance, set_continuing,
    start_annual_budget, start_supplemental_budget,
};
use treasurer_storage::cashbook::{Book, get_cashbook};
use treasurer_storage::deposits::{post_deposit, undeposited};
use treasurer_storage::fiscal_years::create_fiscal_year;
use treasurer_storage::funds::load_fund_template;
use treasurer_storage::month_closing::close_month;
use treasurer_storage::opening_balances::{OpeningDetails, save_opening_balances};
use treasurer_storage::profile::{save_barangay_details, save_signatories};
use treasurer_storage::rcds::{RcdBooklet, cancel_rcd, get_rcd, list_rcds, post_rcd, unreported};
use treasurer_storage::receipts::{
    UnusedReceipt, cancel_receipt, cancel_unused_receipt, correct_receipt, post_receipt,
};
use treasurer_storage::restore::{prepare, replace};
use treasurer_storage::saob::{SaobAmounts, SaobPart, get_saob};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, DATABASE_FILE_NAME, Database, MIGRATIONS, MemoryKeyProvider, Migrator, NewUser,
    SAFETY_COPY_FOLDER,
};

const EVENTS: &str = include_str!("../../../tests/fixtures/golden-month/events.txt");
const EXPECTED: &str = include_str!("../../../tests/fixtures/golden-month/expected.txt");

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-pass-1";

struct Month {
    dir: TempDir,
    db: Database,
    treasurer: Actor,
    now: DateTime<Utc>,
    /// Booklet ids by first number, as events.txt names them.
    booklets: HashMap<String, i64>,
    /// The entry in effect for each booklet and number.
    receipts: HashMap<(String, String), i64>,
    /// RCD ids by number.
    rcds: HashMap<String, i64>,
    /// The bank account's id.
    bank: i64,
}

fn setup() -> Month {
    setup_with(&Migrator::shipped())
}

/// The month's database as made by the version whose migrations are given.
fn setup_with(migrator: &Migrator<'_>) -> Month {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let mut db = Database::open_or_create(&dir.path().join(DATABASE_FILE_NAME), &keys)
        .unwrap()
        .database;
    migrator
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
    let now = "2027-04-05T02:00:00Z".parse().unwrap();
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
        dir,
        db,
        treasurer,
        now,
        booklets: HashMap::new(),
        receipts: HashMap::new(),
        rcds: HashMap::new(),
        bank: 0,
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
            lines: self.lines(lines),
        }
    }

    /// `account fund amount`, separated by `;`.
    fn lines(&self, lines: &str) -> Vec<ReceiptLineDetails> {
        lines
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
            .collect()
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
            ["bank-account", bank, name, number] => {
                let details = BankAccountDetails {
                    bank_name: bank.into(),
                    branch: String::new(),
                    account_name: name.into(),
                    account_number: number.into(),
                };
                self.bank = create_bank_account(&mut self.db, &treasurer, &details, now).unwrap();
            }
            ["opening", month, on_hand, in_bank] => {
                let details = OpeningDetails {
                    start_period_id: self.period(month),
                    lines: vec![OpeningLineDetails {
                        description: "Collections of February".into(),
                        form: "cash".into(),
                        amount: on_hand.into(),
                    }],
                    accounts: vec![(self.bank, in_bank.into())],
                };
                save_opening_balances(&mut self.db, &treasurer, &details, now).unwrap();
            }
            ["deposit", date, slip, ref whole @ ..] => {
                let waiting = undeposited(self.db.connection()).unwrap();
                let details = DepositDetails {
                    date: date.into(),
                    bank_account_id: self.bank,
                    reference: slip.into(),
                    sources: waiting
                        .into_iter()
                        .map(|item| item.source)
                        .filter(|source| match source {
                            DepositSource::Opening { .. } => whole.contains(&"opening"),
                            DepositSource::Rcd { id, .. } => whole
                                .iter()
                                .any(|number| self.rcds.get(*number) == Some(id)),
                        })
                        .collect(),
                };
                post_deposit(&mut self.db, &treasurer, &details, now).unwrap();
            }
            ["credit", date, reference, source, lines] => {
                let details = BankCreditDetails {
                    date: date.into(),
                    bank_account_id: self.bank,
                    reference: reference.into(),
                    source: source.into(),
                    lines: self.lines(lines),
                };
                post_bank_credit(&mut self.db, &treasurer, &details, now).unwrap();
            }
            ["close", month] => {
                let id = self.period(month);
                close_month(&mut self.db, &treasurer, id, now).unwrap();
            }
            ["fiscal-year", year] => {
                create_fiscal_year(&mut self.db, &treasurer, year.parse().unwrap(), now).unwrap();
            }
            ["annual", year, number, date, items] => {
                let year = self.year(year);
                let id = start_annual_budget(&mut self.db, &treasurer, year, now);
                self.budget(id.unwrap(), number, date, None, items);
            }
            ["supplemental", year, number, date, source, items] => {
                let year = self.year(year);
                let id = start_supplemental_budget(&mut self.db, &treasurer, year, now);
                let source = FundingSource::from_key(source).unwrap();
                self.budget(id.unwrap(), number, date, Some(source), items);
            }
            ["continuing", year, account, fund] => {
                let item = posted_items(self.db.connection(), self.year(year))
                    .unwrap()
                    .into_iter()
                    .find(|item| item.account.starts_with(account) && item.fund_code == fund)
                    .unwrap();
                set_continuing(&mut self.db, &treasurer, item.id, true).unwrap();
            }
            _ => panic!("unknown event: {event:?}"),
        }
    }

    fn year(&self, year: &str) -> i64 {
        self.count(&format!("SELECT id FROM fiscal_years WHERE year = {year}"))
    }

    /// Fills in and posts a draft budget.
    fn budget(
        &mut self,
        id: i64,
        number: &str,
        date: &str,
        source: Option<FundingSource>,
        items: &str,
    ) {
        let (treasurer, now) = (self.treasurer, self.now);
        let ordinance = Ordinance {
            number: number.into(),
            date: date.into(),
        };
        save_ordinance(&mut self.db, &treasurer, id, &ordinance, source).unwrap();
        for item in items.split(';') {
            let (class, line) = item.trim().split_once(' ').unwrap();
            let line = self.lines(line).remove(0);
            let details = BudgetItemDetails {
                account_id: line.account_id,
                fund_id: line.fund_id,
                expense_class: class.into(),
                reduces: line.amount.starts_with('-'),
                amount: line.amount.trim_start_matches('-').into(),
            };
            save_budget_item(&mut self.db, &treasurer, id, None, &details).unwrap();
        }
        post_budget(&mut self.db, &treasurer, id, now).unwrap();
    }

    /// The statement at the end of March, and its total a month later.
    fn statement(&self) -> Vec<String> {
        fn row(kind: &str, what: &str, a: &SaobAmounts) -> String {
            format!(
                "{kind}|{what}|{}|{}|{}|{}|{}",
                a.original, a.supplemental, a.total, a.obligations, a.balance
            )
        }
        fn part(lines: &mut Vec<String>, name: &str, part: &SaobPart) {
            for class in &part.classes {
                for line in &class.lines {
                    let what = format!("{} {} {}", line.year, &line.account[..8], line.fund_code);
                    lines.push(row("item", &what, &line.amounts));
                }
                lines.push(row("subtotal", class.class.key(), &class.subtotal));
            }
            lines.push(row("total", name, &part.total));
        }
        let read = |month| get_saob(self.db.connection(), self.year("2027"), month).unwrap();
        let (march, april) = (read(3), read(4));
        let mut lines = vec![format!("saob|{}", march.as_of)];
        part(&mut lines, "current", &march.current);
        part(&mut lines, "continuing", &march.continuing);
        lines.push(row("total", "all", &march.total));
        lines.push(format!("saob|{}", april.as_of));
        lines.push(row("total", "all", &april.total));
        lines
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

impl Month {
    /// Backs the month up and goes on with it as restored on another computer
    /// (M4-07): only the file and its password go there, and it makes its own
    /// key. Returns whether the backup came from an older version.
    fn restore_elsewhere(&mut self) -> bool {
        let usb = TempDir::new().unwrap();
        let password = "synthetic backup password";
        let file = create_backup(
            &mut self.db,
            &self.treasurer,
            usb.path(),
            password,
            HashCost::FAST_FOR_TESTS,
            self.now,
        )
        .unwrap();
        let pc = TempDir::new().unwrap();
        let keys = MemoryKeyProvider::new();
        let path = pc.path().join(DATABASE_FILE_NAME);
        let prepared = prepare(&file, password, &path, None, &keys).unwrap();
        let upgraded = prepared.summary().upgraded;
        replace(&mut None, prepared, &path, &keys, None).unwrap();
        self.db = Database::open_or_create(&path, &keys).unwrap().database;
        self.db.verify_audit_chain().unwrap();
        self.dir = pc;
        upgraded
    }

    fn period(&self, start: &str) -> i64 {
        self.count(&format!(
            "SELECT id FROM accounting_periods WHERE start_date = '{start}'"
        ))
    }

    /// Both books of March, then what April opens with.
    fn books(&self) -> Vec<String> {
        let read = |book, month| {
            get_cashbook(self.db.connection(), book, self.period(month), self.now).unwrap()
        };
        let mut lines = Vec::new();
        for (name, book) in [
            ("treasury", Book::Treasury),
            ("bank", Book::Bank(self.bank)),
        ] {
            let march = read(book, "2027-03-01");
            assert!(march.closed_at.is_some());
            let page = march.page;
            lines.push(format!("book|{name}|{}", page.opening));
            lines.extend(page.lines.iter().map(|line| {
                let entry = &line.entry;
                let (received, paid) = match entry.movement {
                    Movement::In => (entry.amount.to_string(), String::new()),
                    Movement::Out => (String::new(), entry.amount.to_string()),
                };
                format!(
                    "entry|{}|{}|{received}|{paid}|{}",
                    entry.date, entry.reference, line.balance
                )
            }));
            lines.push(format!(
                "closing|{}|{}|{}",
                page.total_in, page.total_out, page.closing
            ));
            lines.push(format!("april|{}", read(book, "2027-04-01").page.opening));
        }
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
    let mut results = month.results();
    results.extend(month.books());
    results.extend(month.statement());
    assert_eq!(results, expected);

    // The same after a backup is restored on another computer (M4-07).
    assert!(!month.restore_elsewhere());
    let mut restored = month.results();
    restored.extend(month.books());
    restored.extend(month.statement());
    assert_eq!(restored, expected);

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

/// A month recorded in the version before months could be closed (migration
/// 0007), backed up there, restored and upgraded here, and then closed and
/// given its budgets: the
/// same totals to the centavo (M4 exit gate).
#[test]
fn an_older_backup_of_the_golden_month_gives_the_same_totals() {
    let older = Migrator::new(&MIGRATIONS[..6], "0.0.6").unwrap();
    let mut month = setup_with(&older);
    // Today's services also look for vouchers (version 9). A temporary table
    // answers them without reaching the database file or its backup.
    month
        .db
        .connection()
        .execute_batch("CREATE TEMP TABLE vouchers (bank_account_id, voucher_date, status)")
        .unwrap();
    let events = records(EVENTS);
    let close = events.iter().position(|event| event[0] == "close");
    let (before, after) = events.split_at(close.unwrap());
    for event in before {
        month.run(event);
    }
    assert_eq!(month.db.schema_version().unwrap(), 6);

    assert!(month.restore_elsewhere());
    assert_eq!(
        month.db.schema_version().unwrap(),
        Migrator::shipped().target_version()
    );
    for event in after {
        month.run(event);
    }
    let expected: Vec<String> = records(EXPECTED)
        .iter()
        .map(|fields| fields.join("|"))
        .collect();
    let mut results = month.results();
    results.extend(month.books());
    results.extend(month.statement());
    assert_eq!(results, expected);
}
