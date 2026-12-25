//! Official receipts and their booklets (M2-01 to M2-04, decision 0015):
//! ranges, sequence, dates, cancelling, correcting, and what the database
//! itself refuses. Synthetic data, temporary folders, in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use chrono::{DateTime, Utc};
use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost};
use treasurer_core::receipts::{BookletDetails, ReceiptDetails, ReceiptLineDetails};
use treasurer_core::{Money, Role};
use treasurer_storage::accounts::{load_account_seed, set_account_active};
use treasurer_storage::booklets::{Booklet, create_booklet, list_booklets, update_booklet};
use treasurer_storage::fiscal_years::create_fiscal_year;
use treasurer_storage::funds::{list_funds, load_fund_template, set_fund_active};
use treasurer_storage::receipts::{
    Receipt, ReceiptFilter, ReceiptStatus, UnusedReceipt, cancel_receipt, cancel_unused_receipt,
    correct_receipt, list_receipts, post_receipt, preview_receipt,
};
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
    /// Barangay Clearance Fees.
    clearance: i64,
    /// Business Clearance Fees.
    business: i64,
    gf: i64,
    sk: i64,
    /// 0000051 to 0000060, received 1 March 2027.
    booklet: i64,
}

fn now() -> DateTime<Utc> {
    "2027-03-31T02:00:00Z".parse().unwrap()
}

fn id_where(db: &Database, sql: &str) -> i64 {
    db.connection().query_row(sql, [], |r| r.get(0)).unwrap()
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
    create_fiscal_year(&mut db, &treasurer, 2027, now()).unwrap();
    load_fund_template(&mut db, &treasurer, now()).unwrap();
    load_account_seed(&mut db, &treasurer, now()).unwrap();
    let booklet = create_booklet(
        &mut db,
        &treasurer,
        &booklet("", "0000051", "0000060"),
        now(),
    )
    .unwrap();
    Setup {
        _dir: dir,
        clearance: id_where(&db, "SELECT id FROM accounts WHERE code = '4-02-010'"),
        business: id_where(&db, "SELECT id FROM accounts WHERE code = '4-02-020'"),
        gf: id_where(&db, "SELECT id FROM funds WHERE code = 'GF'"),
        sk: id_where(&db, "SELECT id FROM funds WHERE code = 'SK'"),
        db,
        admin,
        treasurer,
        booklet,
    }
}

fn booklet(series: &str, first: &str, last: &str) -> BookletDetails {
    BookletDetails {
        series: series.into(),
        first: first.into(),
        last: last.into(),
        next: String::new(),
        received_on: "2027-03-01".into(),
    }
}

fn count(db: &Database, sql: &str) -> i64 {
    id_where(db, sql)
}

fn audits(db: &Database) -> i64 {
    count(db, "SELECT count(*) FROM audit_log")
}

/// The newest audit entry: action, user, entity id, before, after.
fn last_entry(db: &Database) -> (String, i64, String, Option<String>, String) {
    db.connection()
        .query_row(
            "SELECT action, user_id, entity_id, before_json, after_json FROM audit_log \
             ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap()
}

impl Setup {
    /// A cash receipt with one clearance line in the General Fund.
    fn cash(&self, number: &str, date: &str, amount: &str) -> ReceiptDetails {
        ReceiptDetails {
            booklet_id: self.booklet,
            number: number.into(),
            date: date.into(),
            payor: "Synthetic Payor".into(),
            payment_mode: "cash".into(),
            lines: vec![self.line(self.clearance, self.gf, amount)],
            ..ReceiptDetails::default()
        }
    }

    fn line(&self, account_id: i64, fund_id: i64, amount: &str) -> ReceiptLineDetails {
        ReceiptLineDetails {
            account_id,
            fund_id,
            amount: amount.into(),
        }
    }

    fn post(&mut self, details: &ReceiptDetails) -> StorageResult<i64> {
        post_receipt(&mut self.db, &self.treasurer, details, false, now())
    }

    fn unused(&mut self, number: &str, date: &str, skip: bool) -> StorageResult<i64> {
        let unused = UnusedReceipt {
            booklet_id: self.booklet,
            number: number.into(),
            date: date.into(),
            reason: "Torn form".into(),
            allow_skipped: skip,
        };
        cancel_unused_receipt(&mut self.db, &self.treasurer, &unused, now())
    }

    fn receipt(&self, id: i64) -> Receipt {
        list_receipts(self.db.connection(), &ReceiptFilter::default(), 1)
            .unwrap()
            .receipts
            .into_iter()
            .find(|receipt| receipt.id == id)
            .unwrap()
    }

    fn booklet(&self) -> Booklet {
        list_booklets(self.db.connection())
            .unwrap()
            .into_iter()
            .find(|booklet| booklet.id == self.booklet)
            .unwrap()
    }

    /// Runs `change`, expects a refusal, and checks nothing was written.
    fn refused<T: std::fmt::Debug>(
        &mut self,
        change: impl FnOnce(&mut Self) -> StorageResult<T>,
    ) -> StorageError {
        let rows = "SELECT (SELECT count(*) FROM official_receipts) * 1000000 \
                    + (SELECT count(*) FROM official_receipts WHERE status = 'posted') * 1000 \
                    + (SELECT count(*) FROM official_receipt_lines) \
                    + (SELECT count(*) FROM or_booklets)";
        let before = (count(&self.db, rows), audits(&self.db));
        let error = change(self).unwrap_err();
        assert_eq!((count(&self.db, rows), audits(&self.db)), before, "{error}");
        error
    }
}

// ----- Booklets ----------------------------------------------------------------

#[test]
fn a_booklet_is_registered_with_its_audit_entry() {
    let s = setup();
    let stored = s.booklet();
    assert_eq!(stored.range(), "0000051 to 0000060");
    assert_eq!(stored.numbers.next, Some(51));
    assert_eq!(stored.numbers.remaining, 10);
    assert!(!stored.is_used);
    let (action, user, entity, before, after) = last_entry(&s.db);
    assert_eq!(action, "or_booklets.create");
    assert_eq!(
        (user, entity, before),
        (s.treasurer.user_id, s.booklet.to_string(), None)
    );
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["first_number"], "0000051");
    assert_eq!(after["last_number"], "0000060");
}

#[test]
fn overlapping_ranges_of_one_series_are_refused() {
    let mut s = setup();
    for (first, last) in [
        ("0000060", "0000070"),
        ("0000001", "0000051"),
        ("0000055", "0000056"),
        ("0000001", "0000100"),
        // The same numbers printed with fewer zeros.
        ("055", "070"),
    ] {
        let error = s
            .refused(|s| create_booklet(&mut s.db, &s.treasurer, &booklet("", first, last), now()));
        assert!(
            error.to_string().contains("0000051 to 0000060"),
            "{first} to {last}: {error}"
        );
    }
    // Next to it, and the same numbers in another series, are fine.
    create_booklet(
        &mut s.db,
        &s.treasurer,
        &booklet("", "0000061", "0000110"),
        now(),
    )
    .unwrap();
    create_booklet(
        &mut s.db,
        &s.treasurer,
        &booklet("a", "0000051", "0000060"),
        now(),
    )
    .unwrap();
}

#[test]
fn a_booklet_is_fixed_once_a_receipt_uses_it() {
    let mut s = setup();
    let (id, treasurer) = (s.booklet, s.treasurer);
    let wider = booklet("", "0000051", "0000100");
    assert!(update_booklet(&mut s.db, &treasurer, id, &wider, now()).unwrap());
    let (action, _, _, before, after) = last_entry(&s.db);
    assert_eq!(action, "or_booklets.update");
    assert!(before.unwrap().contains("0000060") && after.contains("0000100"));
    // Saving the same details writes nothing.
    let audits_before = audits(&s.db);
    assert!(!update_booklet(&mut s.db, &treasurer, id, &wider, now()).unwrap());
    assert_eq!(audits(&s.db), audits_before);

    s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    let error = s.refused(|s| {
        update_booklet(
            &mut s.db,
            &treasurer,
            id,
            &booklet("", "0000051", "0000060"),
            now(),
        )
    });
    assert!(matches!(error, StorageError::BookletInUse), "{error}");
}

#[test]
fn a_half_used_booklet_starts_at_its_next_number() {
    let mut s = setup();
    let mut details = booklet("B", "001", "050");
    details.next = "023".into();
    s.booklet = create_booklet(&mut s.db, &s.treasurer, &details, now()).unwrap();
    assert_eq!(s.booklet().numbers.next, Some(23));
    assert_eq!(s.booklet().numbers.remaining, 28);
    let error = s.refused(|s| s.post(&s.cash("22", "2027-03-02", "50")));
    assert!(error.to_string().contains("022 B is not in this booklet"));
    let id = s.post(&s.cash("23", "2027-03-02", "50")).unwrap();
    assert_eq!(s.receipt(id).number, "023 B");
}

// ----- Recording -----------------------------------------------------------------

#[test]
fn a_receipt_is_saved_with_its_lines_and_one_audit_entry() {
    let mut s = setup();
    let mut details = s.cash("0000051", "2027-03-02", "100.10");
    details.lines = vec![
        s.line(s.clearance, s.gf, "100.10"),
        s.line(s.business, s.sk, "1,250.25"),
    ];
    details.payment_mode = "check".into();
    details.check_bank = "Sample Bank".into();
    details.check_number = "000123".into();
    details.check_date = "2027-03-01".into();
    let before = audits(&s.db);
    let id = s.post(&details).unwrap();
    assert_eq!(audits(&s.db), before + 1);

    let stored = s.receipt(id);
    assert_eq!(stored.number, "0000051");
    assert_eq!(stored.status, ReceiptStatus::Posted);
    assert_eq!(stored.total, Money::from_centavos(135_035));
    assert_eq!(stored.lines.len(), 2);
    assert_eq!(stored.lines[1].fund_code, "SK");
    assert_eq!(stored.lines[1].amount, Money::from_centavos(125_025));
    assert_eq!(
        stored.payment.unwrap().label(),
        "Check 000123, Sample Bank, 2027-03-01"
    );
    assert_eq!(
        count(
            &s.db,
            "SELECT month FROM accounting_periods p JOIN official_receipts r ON r.period_id = p.id"
        ),
        3
    );

    let (action, user, entity, _, after) = last_entry(&s.db);
    assert_eq!(
        (action.as_str(), user, entity),
        ("receipts.post", s.treasurer.user_id, id.to_string())
    );
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["total_centavos"], 135_035);
    assert_eq!(after["lines"][0]["account"], "4-02-010");
    assert_eq!(after["lines"][1]["amount_centavos"], 125_025);
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());

    // The account and the funds are now used, so their codes are fixed.
    let funds = list_funds(s.db.connection()).unwrap();
    let used: Vec<&str> = funds
        .iter()
        .filter(|fund| fund.is_used)
        .map(|fund| fund.code.as_str())
        .collect();
    assert_eq!(used, ["GF", "SK"]);
}

#[test]
fn a_number_is_never_recorded_twice_or_outside_its_booklet() {
    let mut s = setup();
    s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    let error = s.refused(|s| s.post(&s.cash("0051", "2027-03-02", "50")));
    assert_eq!(
        error.to_string(),
        "Receipt 0000051 is already recorded. Nothing was changed."
    );
    for number in ["50", "61", "1"] {
        let error = s.refused(|s| s.post(&s.cash(number, "2027-03-02", "50")));
        assert!(
            matches!(error, StorageError::ReceiptNumberNotInBooklet { .. }),
            "{number}: {error}"
        );
    }
    let mut details = s.cash("52", "2027-03-02", "50");
    details.booklet_id = 999;
    let error = s.refused(|s| s.post(&details));
    assert!(matches!(error, StorageError::RecordNotFound { .. }));
}

#[test]
fn skipping_numbers_needs_a_confirmation_and_lists_them_as_missing() {
    let mut s = setup();
    let skipping = s.cash("54", "2027-03-02", "50");
    let preview = preview_receipt(s.db.connection(), &skipping, None, now()).unwrap();
    assert_eq!(preview.skipped, "0000051 to 0000053");
    let error = s.refused(|s| s.post(&skipping));
    assert!(error.to_string().contains("0000051 to 0000053"), "{error}");
    post_receipt(&mut s.db, &s.treasurer, &skipping, true, now()).unwrap();
    assert_eq!(s.booklet().numbers.missing, [51, 52, 53]);
    assert_eq!(s.booklet().numbers.next, Some(55));

    // Filling the gap needs no confirmation.
    s.post(&s.cash("52", "2027-03-02", "50")).unwrap();
    s.unused("51", "2027-03-02", false).unwrap();
    assert_eq!(s.booklet().numbers.missing, [53]);
    let error = s.refused(|s| s.unused("57", "2027-03-02", false));
    assert!(matches!(error, StorageError::ReceiptNumbersSkipped { .. }));
}

#[test]
fn the_date_must_fit_the_booklet_the_sequence_and_an_open_month() {
    let mut s = setup();
    let refused = |s: &mut Setup, number: &str, date: &str, expected: &str| {
        let error = s.refused(|s| s.post(&s.cash(number, date, "50")));
        assert!(error.to_string().contains(expected), "{date}: {error}");
    };
    refused(&mut s, "51", "2027-02-28", "received on 2027-03-01");
    refused(&mut s, "51", "2027-04-01", "in the future");
    s.post(&s.cash("51", "2027-03-05", "50")).unwrap();
    refused(&mut s, "52", "2027-03-04", "0000051, which comes before it");
    let later = s.cash("55", "2027-03-10", "50");
    post_receipt(&mut s.db, &s.treasurer, &later, true, now()).unwrap();
    refused(&mut s, "53", "2027-03-11", "0000055, which comes after it");
    // The same day as a neighbour is fine.
    s.post(&s.cash("53", "2027-03-10", "50")).unwrap();

    // Test set-up only: closing itself is tested in month_closing.rs.
    s.db.connection()
        .execute_batch(
            "DROP TRIGGER accounting_periods_closed_by_closing; \
             UPDATE accounting_periods SET status = 'closed', closed_at = '2027-03-31T00:00:00Z' \
             WHERE month = 3",
        )
        .unwrap();
    refused(&mut s, "56", "2027-03-12", "its month is closed");
    let treasurer = s.treasurer;
    let id = id_where(&s.db, "SELECT min(id) FROM official_receipts");
    let error = s.refused(|s| cancel_receipt(&mut s.db, &treasurer, id, "Late", now()));
    assert!(error.to_string().contains("its month is closed"));
}

#[test]
fn a_receipt_needs_its_fiscal_year() {
    let mut s = setup();
    let mut details = booklet("OLD", "1", "50");
    details.received_on = "2026-12-01".into();
    s.booklet = create_booklet(&mut s.db, &s.treasurer, &details, now()).unwrap();
    let error = s.refused(|s| s.post(&s.cash("1", "2026-12-15", "50")));
    assert!(
        error
            .to_string()
            .contains("fiscal year has not been created")
    );
}

#[test]
fn only_active_income_accounts_and_active_funds_are_accepted() {
    let mut s = setup();
    let treasurer = s.treasurer;
    let expense = id_where(&s.db, "SELECT id FROM accounts WHERE code = '5-02-030'");
    let mut details = s.cash("51", "2027-03-02", "50");
    for account in [expense, 9999] {
        details.lines[0].account_id = account;
        let error = s.refused(|s| s.post(&details));
        assert!(error.to_string().contains("active income account"));
    }
    set_account_active(&mut s.db, &treasurer, s.clearance, false, now()).unwrap();
    details.lines[0].account_id = s.clearance;
    let error = s.refused(|s| s.post(&details));
    assert!(error.to_string().contains("active income account"));
    set_fund_active(&mut s.db, &treasurer, s.sk, false, now()).unwrap();
    details.lines = vec![s.line(s.business, s.sk, "50")];
    let error = s.refused(|s| s.post(&details));
    assert!(error.to_string().contains("active fund"));
}

#[test]
fn a_preview_saves_nothing() {
    let mut s = setup();
    let rows = audits(&s.db);
    let preview = preview_receipt(
        s.db.connection(),
        &s.cash("51", "2027-03-02", "50"),
        None,
        now(),
    )
    .unwrap();
    assert_eq!(preview.number, "0000051");
    assert_eq!(preview.receipt.total, Money::from_centavos(5_000));
    assert_eq!(
        preview.line_labels,
        ["4-02-010 Barangay Clearance Fees (GF)"]
    );
    assert_eq!(count(&s.db, "SELECT count(*) FROM official_receipts"), 0);
    assert_eq!(audits(&s.db), rows);
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

// ----- Cancelling and correcting -------------------------------------------------

#[test]
fn a_cancelled_receipt_keeps_its_number_and_its_record() {
    let mut s = setup();
    let treasurer = s.treasurer;
    let id = s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    let error = s.refused(|s| cancel_receipt(&mut s.db, &treasurer, id, "  ", now()));
    assert!(error.to_string().contains("reason"));
    cancel_receipt(&mut s.db, &treasurer, id, "Payor left", now()).unwrap();
    let stored = s.receipt(id);
    assert_eq!(stored.status, ReceiptStatus::Cancelled);
    assert_eq!(stored.reason.as_deref(), Some("Payor left"));
    assert_eq!(stored.lines.len(), 1, "what was recorded stays readable");
    let (action, _, _, before, after) = last_entry(&s.db);
    assert_eq!(action, "receipts.cancel");
    assert!(before.unwrap().contains("\"total_centavos\":5000"));
    assert!(after.contains("Payor left"));

    // The number is used for good, and it can't be cancelled or corrected
    // again.
    assert_eq!(s.booklet().numbers.next, Some(52));
    let error = s.refused(|s| s.post(&s.cash("51", "2027-03-02", "50")));
    assert!(matches!(error, StorageError::ReceiptNumberTaken { .. }));
    let error = s.refused(|s| cancel_receipt(&mut s.db, &treasurer, id, "Again", now()));
    assert!(matches!(error, StorageError::ReceiptNotPosted));
    let fixed = s.cash("51", "2027-03-02", "60");
    let error =
        s.refused(|s| correct_receipt(&mut s.db, &treasurer, id, &fixed, "Typo", false, now()));
    assert!(matches!(error, StorageError::ReceiptNotPosted));
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn a_spoiled_form_is_recorded_with_nothing_collected() {
    let mut s = setup();
    let id = s.unused("51", "2027-03-02", false).unwrap();
    let stored = s.receipt(id);
    assert_eq!(stored.status, ReceiptStatus::Cancelled);
    assert_eq!((stored.payor, stored.payment), (None, None));
    assert_eq!(stored.total, Money::from_centavos(0));
    assert_eq!(last_entry(&s.db).0, "receipts.cancel_unused");
    let error = s.refused(|s| s.unused("51", "2027-03-02", false));
    assert!(matches!(error, StorageError::ReceiptNumberTaken { .. }));
}

#[test]
fn a_correction_replaces_the_entry_and_keeps_both() {
    let mut s = setup();
    let treasurer = s.treasurer;
    let old = s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    s.post(&s.cash("52", "2027-03-03", "70")).unwrap();
    let fixed = s.cash("51", "2027-03-02", "500");
    // The entry's own number does not count as taken.
    assert!(preview_receipt(s.db.connection(), &fixed, Some(old), now()).is_ok());
    let new = correct_receipt(
        &mut s.db,
        &treasurer,
        old,
        &fixed,
        "Typed 50 instead of 500",
        false,
        now(),
    )
    .unwrap();
    assert_eq!(s.receipt(old).status, ReceiptStatus::Replaced);
    assert_eq!(s.receipt(old).total, Money::from_centavos(5_000));
    assert_eq!(s.receipt(new).total, Money::from_centavos(50_000));
    assert_eq!(s.receipt(new).number, "0000051");
    let (action, _, entity, before, after) = last_entry(&s.db);
    assert_eq!(
        (action.as_str(), entity),
        ("receipts.correct", new.to_string())
    );
    assert!(before.unwrap().contains("\"total_centavos\":5000"));
    assert!(after.contains("\"total_centavos\":50000") && after.contains("Typed 50"));

    // The money in effect counts the number once.
    assert_eq!(
        count(
            &s.db,
            "SELECT sum(total_centavos) FROM official_receipts WHERE status = 'posted'"
        ),
        57_000
    );

    // The same rules apply as for a new receipt.
    let error =
        s.refused(|s| correct_receipt(&mut s.db, &treasurer, new, &fixed, "x", false, now()));
    assert!(matches!(error, StorageError::NothingToCorrect), "{error}");
    let taken = s.cash("52", "2027-03-03", "500");
    let error =
        s.refused(|s| correct_receipt(&mut s.db, &treasurer, new, &taken, "x", false, now()));
    assert!(matches!(error, StorageError::ReceiptNumberTaken { .. }));
    let late = s.cash("51", "2027-03-04", "500");
    let error =
        s.refused(|s| correct_receipt(&mut s.db, &treasurer, new, &late, "x", false, now()));
    assert!(matches!(error, StorageError::ReceiptDateRefused { .. }));
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

#[test]
fn a_wrongly_typed_number_can_be_corrected_and_is_free_again() {
    let mut s = setup();
    let treasurer = s.treasurer;
    let wrong = s.cash("52", "2027-03-02", "50");
    let id = post_receipt(&mut s.db, &treasurer, &wrong, true, now()).unwrap();
    let right = s.cash("51", "2027-03-02", "50");
    correct_receipt(&mut s.db, &treasurer, id, &right, "Was 51", false, now()).unwrap();
    assert_eq!(s.booklet().numbers.next, Some(52));
    assert!(s.booklet().numbers.missing.is_empty());
    s.post(&s.cash("52", "2027-03-02", "50")).unwrap();
}

/// The safeguards on a corrected number: the wrong number stays on record
/// and in the audit log for good, and it can only be recorded again as a new
/// receipt that passes every check.
#[test]
fn a_wrong_number_stays_on_record_and_is_not_reused_improperly() {
    let mut s = setup();
    let treasurer = s.treasurer;
    let entries = |s: &Setup| -> Vec<(String, ReceiptStatus)> {
        let mut all = list_receipts(s.db.connection(), &ReceiptFilter::default(), 1)
            .unwrap()
            .receipts;
        all.sort_by_key(|receipt| receipt.id);
        all.into_iter().map(|r| (r.number, r.status)).collect()
    };
    s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    let wrong = s.cash("54", "2027-03-05", "70");
    let wrong_id = post_receipt(&mut s.db, &treasurer, &wrong, true, now()).unwrap();
    let posted_entry = last_entry(&s.db);
    let right = s.cash("52", "2027-03-05", "70");
    let right_id = correct_receipt(
        &mut s.db,
        &treasurer,
        wrong_id,
        &right,
        "Number typed as 54 instead of 52",
        false,
        now(),
    )
    .unwrap();

    // The wrong entry keeps its number, amount and reason.
    let old = s.receipt(wrong_id);
    assert_eq!(old.number, "0000054");
    assert_eq!(old.status, ReceiptStatus::Replaced);
    assert_eq!(old.total, Money::from_centavos(7_000));
    assert_eq!(
        old.reason.as_deref(),
        Some("Number typed as 54 instead of 52")
    );
    // Both audit entries name it, and the correction links the two.
    assert!(posted_entry.4.contains("0000054"));
    let (action, user, entity, before, after) = last_entry(&s.db);
    assert_eq!(action, "receipts.correct");
    assert_eq!((user, entity), (treasurer.user_id, right_id.to_string()));
    assert!(before.unwrap().contains("0000054"));
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["number"], "0000052");
    assert_eq!(after["replaces_entry"], wrong_id);
    assert_eq!(after["reason"], "Number typed as 54 instead of 52");

    // The replaced entry can't be brought back, changed or removed.
    let again = s.cash("55", "2027-03-05", "70");
    let error =
        s.refused(|s| correct_receipt(&mut s.db, &treasurer, wrong_id, &again, "x", true, now()));
    assert!(matches!(error, StorageError::ReceiptNotPosted));
    let error = s.refused(|s| cancel_receipt(&mut s.db, &treasurer, wrong_id, "x", now()));
    assert!(matches!(error, StorageError::ReceiptNotPosted));
    for sql in [
        format!("DELETE FROM official_receipts WHERE id = {wrong_id}"),
        format!("UPDATE official_receipts SET receipt_number = 55 WHERE id = {wrong_id}"),
        format!(
            "UPDATE official_receipts SET status = 'posted', status_reason = NULL, \
             status_at = NULL, status_by_user_id = NULL WHERE id = {wrong_id}"
        ),
    ] {
        assert!(s.db.connection().execute(&sql, []).is_err(), "{sql}");
    }

    // Recording 54 later is an ordinary new receipt: not out of sequence
    // without a confirmation, not out of date order, and only once.
    let real = s.cash("54", "2027-03-06", "90");
    let error = s.refused(|s| s.post(&real));
    assert!(matches!(error, StorageError::ReceiptNumbersSkipped { .. }));
    s.post(&s.cash("53", "2027-03-06", "80")).unwrap();
    let early = s.cash("54", "2027-03-05", "90");
    let error = s.refused(|s| s.post(&early));
    assert!(matches!(error, StorageError::ReceiptDateRefused { .. }));
    let real_id = s.post(&real).unwrap();
    let error = s.refused(|s| s.post(&real));
    assert!(matches!(error, StorageError::ReceiptNumberTaken { .. }));

    // A cancelled number is never free again, by correction or otherwise.
    cancel_receipt(&mut s.db, &treasurer, real_id, "Void", now()).unwrap();
    let onto = s.cash("54", "2027-03-06", "80");
    let id_53 = id_where(
        &s.db,
        "SELECT id FROM official_receipts WHERE receipt_number = 53",
    );
    let error =
        s.refused(|s| correct_receipt(&mut s.db, &treasurer, id_53, &onto, "x", true, now()));
    assert!(matches!(error, StorageError::ReceiptNumberTaken { .. }));
    let error = s.refused(|s| s.post(&onto));
    assert!(matches!(error, StorageError::ReceiptNumberTaken { .. }));

    let expected: Vec<(String, ReceiptStatus)> = [
        ("0000051", ReceiptStatus::Posted),
        ("0000054", ReceiptStatus::Replaced),
        ("0000052", ReceiptStatus::Posted),
        ("0000053", ReceiptStatus::Posted),
        ("0000054", ReceiptStatus::Cancelled),
    ]
    .map(|(number, status)| (number.to_owned(), status))
    .into();
    assert_eq!(entries(&s), expected);
    assert!(s.db.verify_audit_chain().unwrap().status().is_intact());
}

// ----- Who, and what the database refuses ------------------------------------------

#[test]
fn the_administrator_cannot_record_cancel_or_correct() {
    let mut s = setup();
    let admin = s.admin;
    let id = s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    let details = s.cash("52", "2027-03-02", "50");
    let unused = UnusedReceipt::default();
    let new_booklet = booklet("Z", "1", "50");
    let booklet_id = s.booklet;
    let refusals = [
        s.refused(|s| post_receipt(&mut s.db, &admin, &details, true, now())),
        s.refused(|s| cancel_receipt(&mut s.db, &admin, id, "x", now())),
        s.refused(|s| cancel_unused_receipt(&mut s.db, &admin, &unused, now())),
        s.refused(|s| correct_receipt(&mut s.db, &admin, id, &details, "x", true, now())),
        s.refused(|s| create_booklet(&mut s.db, &admin, &new_booklet, now())),
        s.refused(|s| update_booklet(&mut s.db, &admin, booklet_id, &new_booklet, now())),
    ];
    for error in refusals {
        assert!(matches!(error, StorageError::PermissionDenied), "{error}");
    }
}

#[test]
fn sqlite_itself_refuses_to_alter_or_delete_a_receipt() {
    let mut s = setup();
    let treasurer = s.treasurer;
    let id = s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    let cancelled = s.post(&s.cash("52", "2027-03-02", "50")).unwrap();
    cancel_receipt(&mut s.db, &treasurer, cancelled, "Void", now()).unwrap();
    let status = "status_reason = 'x', status_at = 'x', status_by_user_id = 1";
    for sql in [
        format!("UPDATE official_receipts SET total_centavos = 1 WHERE id = {id}"),
        format!("UPDATE official_receipts SET payor = 'Other' WHERE id = {id}"),
        format!("UPDATE official_receipts SET receipt_date = '2027-03-03' WHERE id = {id}"),
        format!("UPDATE official_receipts SET receipt_number = 53 WHERE id = {id}"),
        // Changing the amount while cancelling.
        format!(
            "UPDATE official_receipts SET status = 'cancelled', {status}, total_centavos = 1 \
             WHERE id = {id}"
        ),
        // Bringing a cancelled receipt back, or changing its reason.
        format!(
            "UPDATE official_receipts SET status = 'posted', status_reason = NULL, \
             status_at = NULL, status_by_user_id = NULL WHERE id = {cancelled}"
        ),
        format!("UPDATE official_receipts SET status_reason = 'x' WHERE id = {cancelled}"),
        "DELETE FROM official_receipts".to_owned(),
        "UPDATE official_receipt_lines SET amount_centavos = 1".to_owned(),
        "DELETE FROM official_receipt_lines".to_owned(),
        // Adding a line to a complete receipt.
        format!(
            "INSERT INTO official_receipt_lines (receipt_id, line_number, account_id, fund_id, \
             amount_centavos) VALUES ({id}, 2, {}, {}, 1)",
            s.clearance, s.gf
        ),
        "UPDATE or_booklets SET last_number = 99".to_owned(),
        "DELETE FROM or_booklets".to_owned(),
        // A second entry in effect for the same number, or one outside the
        // booklet.
        format!(
            "INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
             total_centavos, status, status_reason, status_at, status_by_user_id, \
             created_by_user_id, created_at) \
             SELECT booklet_id, receipt_number, receipt_date, period_id, 0, 'cancelled', 'x', \
             'x', 1, 1, 'x' FROM official_receipts WHERE id = {id}"
        ),
        format!(
            "INSERT INTO official_receipts (booklet_id, receipt_number, receipt_date, period_id, \
             total_centavos, status, status_reason, status_at, status_by_user_id, \
             created_by_user_id, created_at) \
             SELECT booklet_id, 61, receipt_date, period_id, 0, 'cancelled', 'x', 'x', 1, 1, 'x' \
             FROM official_receipts WHERE id = {id}"
        ),
    ] {
        assert!(s.db.connection().execute(&sql, []).is_err(), "{sql}");
    }
    assert_eq!(s.receipt(id).total, Money::from_centavos(5_000));
}

#[test]
fn a_broken_audit_chain_refuses_every_change() {
    let mut s = setup();
    let treasurer = s.treasurer;
    let id = s.post(&s.cash("51", "2027-03-02", "50")).unwrap();
    s.db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    s.db.verify_audit_chain().unwrap();
    let details = s.cash("52", "2027-03-02", "50");
    let fixed = s.cash("51", "2027-03-02", "60");
    for error in [
        s.refused(|s| s.post(&details)),
        s.refused(|s| s.unused("52", "2027-03-02", false)),
        s.refused(|s| cancel_receipt(&mut s.db, &treasurer, id, "x", now())),
        s.refused(|s| correct_receipt(&mut s.db, &treasurer, id, &fixed, "x", false, now())),
        s.refused(|s| create_booklet(&mut s.db, &treasurer, &booklet("Z", "1", "5"), now())),
    ] {
        assert!(matches!(error, StorageError::AuditChainBroken), "{error}");
    }
}

// ----- The list --------------------------------------------------------------------

#[test]
fn the_list_searches_filters_and_pages() {
    let mut s = setup();
    s.booklet =
        create_booklet(&mut s.db, &s.treasurer, &booklet("C", "001", "120"), now()).unwrap();
    for number in 1..=60 {
        let mut details = s.cash(&number.to_string(), "2027-03-02", "10");
        if number > 55 {
            details.date = "2027-03-20".into();
            details.payor = "100% Synthetic_Store".into();
        }
        s.post(&details).unwrap();
    }
    let list = |query: &str, from: Option<&str>, to: Option<&str>, page| {
        let date = |text: Option<&str>| text.map(|t| treasurer_core::parse_iso_date(t).unwrap());
        list_receipts(
            s.db.connection(),
            &ReceiptFilter {
                query: query.into(),
                from: date(from),
                to: date(to),
            },
            page,
        )
    };
    let all = list("", None, None, 1).unwrap();
    assert_eq!((all.total, all.pages, all.receipts.len()), (60, 2, 50));
    assert_eq!(all.receipts[0].number, "060 C");
    assert_eq!(list("", None, None, 9).unwrap().page, 2);
    assert_eq!(list("007 c", None, None, 1).unwrap().total, 1);
    // % and _ are plain characters.
    assert_eq!(list("100%", None, None, 1).unwrap().total, 5);
    assert_eq!(list("%", None, None, 1).unwrap().total, 5);
    assert_eq!(list("s_n", None, None, 1).unwrap().total, 0);
    assert_eq!(list("", Some("2027-03-03"), None, 1).unwrap().total, 5);
    assert_eq!(list("", None, Some("2027-03-03"), 1).unwrap().total, 55);
    assert!(list("", Some("2027-03-03"), Some("2027-03-02"), 1).is_err());
}
