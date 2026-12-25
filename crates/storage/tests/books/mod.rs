//! Shared set-up for the cashbook and month closing tests: two fiscal years,
//! two bank accounts and short ways to post each kind of record. Synthetic
//! data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used, dead_code)]

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::bank_credits::BankCreditDetails;
use treasurer_core::deposits::{
    BankAccountDetails, DepositDetails, DepositSource, OpeningLineDetails,
};
use treasurer_core::receipts::{BookletDetails, ReceiptDetails, ReceiptLineDetails};
use treasurer_core::{BarangayDetails, Money, Role, Signatories};
use treasurer_storage::accounts::load_account_seed;
use treasurer_storage::bank_accounts::create_bank_account;
use treasurer_storage::bank_credits::{cancel_bank_credit, post_bank_credit};
use treasurer_storage::booklets::create_booklet;
use treasurer_storage::cashbook::{Book, Cashbook, get_cashbook};
use treasurer_storage::deposits::{post_deposit, undeposited};
use treasurer_storage::fiscal_years::create_fiscal_year;
use treasurer_storage::funds::load_fund_template;
use treasurer_storage::month_closing::close_month;
use treasurer_storage::opening_balances::{OpeningDetails, save_opening_balances};
use treasurer_storage::profile::{save_barangay_details, save_signatories};
use treasurer_storage::rcds::post_rcd;
use treasurer_storage::receipts::post_receipt;
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser, SAFETY_COPY_FOLDER,
    StorageError, StorageResult,
};

pub const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
pub const PASSWORD: &str = "synthetic-pass-1";

pub struct Setup {
    pub _dir: TempDir,
    pub db: Database,
    pub admin: Actor,
    pub treasurer: Actor,
    pub now: DateTime<Utc>,
    pub booklet: i64,
    pub next_receipt: i64,
    /// Two bank accounts.
    pub banks: [i64; 2],
}

/// Fiscal years 2027 and 2028, a booklet and two bank accounts, seen on 28
/// February 2028. The opening balances are not saved yet.
pub fn setup() -> Setup {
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

pub fn account(number: &str) -> BankAccountDetails {
    BankAccountDetails {
        bank_name: "Synthetic Bank".into(),
        branch: String::new(),
        account_name: "Barangay Synthetic".into(),
        account_number: number.into(),
    }
}

pub fn amount(centavos: i64) -> String {
    Money::from_centavos(centavos).to_string().replace('₱', "")
}

impl Setup {
    pub fn count(&self, sql: &str) -> i64 {
        self.db
            .connection()
            .query_row(sql, [], |r| r.get(0))
            .unwrap()
    }

    pub fn period(&self, start: &str) -> i64 {
        self.count(&format!(
            "SELECT id FROM accounting_periods WHERE start_date = '{start}'"
        ))
    }

    /// Opening balances in centavos: cash on hand, then each bank account.
    pub fn try_open(&mut self, start: &str, on_hand: i64, banks: [i64; 2]) -> StorageResult<bool> {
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

    pub fn open(&mut self, start: &str, on_hand: i64, banks: [i64; 2]) {
        self.try_open(start, on_hand, banks).unwrap();
    }

    pub fn collection_line(&self, centavos: i64) -> ReceiptLineDetails {
        ReceiptLineDetails {
            account_id: self.count("SELECT id FROM accounts WHERE code = '4-02-010'"),
            fund_id: self.count("SELECT id FROM funds WHERE code = 'GF'"),
            amount: amount(centavos),
        }
    }

    pub fn receipt(&mut self, date: &str, mode: &str, centavos: i64) {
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

    pub fn rcd(&mut self, to: &str) -> i64 {
        post_rcd(&mut self.db, &self.treasurer, to, self.now).unwrap()
    }

    pub fn deposit(&mut self, date: &str, bank: i64, slip: &str, sources: &[DepositSource]) -> i64 {
        let details = DepositDetails {
            date: date.into(),
            bank_account_id: bank,
            reference: slip.into(),
            sources: sources.to_vec(),
        };
        post_deposit(&mut self.db, &self.treasurer, &details, self.now).unwrap()
    }

    /// Everything undeposited, oldest first.
    pub fn waiting(&self) -> Vec<(DepositSource, i64, String)> {
        undeposited(self.db.connection())
            .unwrap()
            .into_iter()
            .map(|item| (item.source, item.amount.centavos(), item.date))
            .collect()
    }

    pub fn credit_details(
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

    pub fn post(&mut self, details: &BankCreditDetails) -> StorageResult<i64> {
        post_bank_credit(&mut self.db, &self.treasurer, details, self.now)
    }

    pub fn credit(&mut self, date: &str, bank: i64, memo: &str, centavos: i64) -> i64 {
        let details = self.credit_details(date, bank, memo, &[centavos]);
        self.post(&details).unwrap()
    }

    pub fn cancel_credit(&mut self, id: i64) -> StorageResult<()> {
        cancel_bank_credit(&mut self.db, &self.treasurer, id, "Wrong amount", self.now)
    }

    pub fn book(&self, book: Book, month: &str) -> Cashbook {
        get_cashbook(self.db.connection(), book, self.period(month), self.now).unwrap()
    }

    /// Opening, in, out and closing, in centavos.
    pub fn totals(&self, book: Book, month: &str) -> [i64; 4] {
        let page = self.book(book, month).page;
        [page.opening, page.total_in, page.total_out, page.closing].map(Money::centavos)
    }

    /// Runs `change`, expects a refusal, and checks nothing was written.
    pub fn refused<T: std::fmt::Debug>(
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

    pub fn sqlite_refuses(&self, sql: &str, message: &str) {
        let error = self.db.connection().execute(sql, []).unwrap_err();
        assert!(error.to_string().contains(message), "{sql}: {error}");
    }

    pub fn last_audit(&self) -> (String, String) {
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

    pub fn close(&mut self, month: &str) {
        let id = self.period(month);
        close_month(&mut self.db, &self.treasurer, id, self.now).unwrap();
    }

    pub fn chain_is_intact(&mut self) -> bool {
        self.db.verify_audit_chain().unwrap().status().is_intact()
    }
}
