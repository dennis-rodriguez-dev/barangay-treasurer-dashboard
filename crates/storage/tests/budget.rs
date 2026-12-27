//! Budgets (M5-01, M5-02, M5-04, M5-05, decision 0020): drafts, posting,
//! cancelling, supplemental budgets, the continuing mark, and what SQLite
//! itself refuses. Synthetic data, temporary
//! folders, in-memory key.

#![allow(clippy::unwrap_used)]

mod books;

use books::{Setup, setup};
use treasurer_core::Money;
use treasurer_core::budget::{
    BudgetItemDetails, ExpenseClass, FundingSource, MAX_BUDGET_LINES, Ordinance,
};
use treasurer_storage::accounts::{create_account, search_accounts, set_account_active};
use treasurer_storage::budget::{
    BudgetKind, BudgetStatus, cancel_budget, continuing_items, copy_cancelled_budget,
    discard_draft, get_budget_lines, get_entry, list_entries, posted_items, preview_budget,
    remove_budget_item, save_budget_item, save_ordinance, set_continuing, start_annual_budget,
    start_supplemental_budget, totals,
};
use treasurer_storage::saob::{Saob, SaobPart, get_saob};
use treasurer_storage::{StorageError, StorageResult};

/// Items worked out by hand: 600,000.00 + 100,000.00 + 80,000.00 +
/// 200,000.00 = 980,000.00.
const ITEMS: [(&str, &str, &str, &str); 4] = [
    ("5-01-010", "GF", "ps", "600,000.00"),
    ("5-04-010", "DF", "co", "200,000.00"),
    ("5-02-190", "SK", "mooe", "80,000.00"),
    ("5-02-030", "GF", "mooe", "100,000.00"),
];

fn year(s: &Setup, year: i32) -> i64 {
    s.count(&format!("SELECT id FROM fiscal_years WHERE year = {year}"))
}

fn item(s: &Setup, account: &str, fund: &str, class: &str, amount: &str) -> BudgetItemDetails {
    BudgetItemDetails {
        account_id: s.count(&format!("SELECT id FROM accounts WHERE code = '{account}'")),
        fund_id: s.count(&format!("SELECT id FROM funds WHERE code = '{fund}'")),
        expense_class: class.into(),
        amount: amount.into(),
        reduces: false,
    }
}

fn start(s: &mut Setup, year_id: i64) -> StorageResult<i64> {
    start_annual_budget(&mut s.db, &s.treasurer, year_id, s.now)
}

fn ordinance(s: &mut Setup, id: i64, number: &str, date: &str) -> StorageResult<()> {
    let ordinance = Ordinance {
        number: number.into(),
        date: date.into(),
    };
    save_ordinance(&mut s.db, &s.treasurer, id, &ordinance, None)
}

fn save(
    s: &mut Setup,
    id: i64,
    line: Option<i64>,
    details: &BudgetItemDetails,
) -> StorageResult<()> {
    save_budget_item(&mut s.db, &s.treasurer, id, line, details)
}

fn post(s: &mut Setup, id: i64) -> StorageResult<()> {
    treasurer_storage::budget::post_budget(&mut s.db, &s.treasurer, id, s.now)
}

fn cancel(s: &mut Setup, id: i64) -> StorageResult<()> {
    cancel_budget(&mut s.db, &s.treasurer, id, "Wrong amount", s.now)
}

/// The 2027 draft with [`ITEMS`] and its ordinance.
fn drafted(s: &mut Setup) -> i64 {
    let year = year(s, 2027);
    let id = start(s, year).unwrap();
    ordinance(s, id, "2026-05", "2026-10-15").unwrap();
    for (account, fund, class, amount) in ITEMS {
        let details = item(s, account, fund, class, amount);
        save(s, id, None, &details).unwrap();
    }
    id
}

/// Runs `change`, expects a refusal, and checks that no budget row, budget
/// item or audit entry was written.
fn refused<T: std::fmt::Debug>(
    s: &mut Setup,
    change: impl FnOnce(&mut Setup) -> StorageResult<T>,
) -> StorageError {
    fn rows(s: &Setup) -> Vec<String> {
        [
            "SELECT group_concat(id || status || ordinance_number, ';') FROM budget_entries",
            "SELECT group_concat(id || ':' || account_id || ':' || amount_centavos, ';') \
             FROM budget_entry_lines",
            "SELECT group_concat(id || expense_class || is_continuing, ';') FROM appropriations",
            "SELECT count(*) || '' FROM audit_log",
        ]
        .iter()
        .map(|sql| {
            s.db.connection()
                .query_row(sql, [], |r| r.get::<_, Option<String>>(0))
                .unwrap()
                .unwrap_or_default()
        })
        .collect()
    }
    let before = rows(s);
    let error = change(s).unwrap_err();
    assert_eq!(rows(s), before, "{error}");
    error
}

#[test]
fn a_budget_is_drafted_posted_and_added_up_to_the_centavo() {
    let mut s = setup();
    let year = year(&s, 2027);
    let id = drafted(&mut s);
    assert!(
        posted_items(s.db.connection(), year).unwrap().is_empty(),
        "a draft counts nowhere"
    );

    let (draft, preview) = preview_budget(s.db.connection(), id, s.now).unwrap();
    assert_eq!((draft.year, draft.item_count), (2027, 4));
    assert_eq!(preview.total, Money::from_centavos(98_000_000));
    post(&mut s, id).unwrap();

    let entry = get_entry(s.db.connection(), id).unwrap();
    assert_eq!(entry.status, BudgetStatus::Posted);
    let items = posted_items(s.db.connection(), year).unwrap();
    // By class, then fund, then account.
    let shown: Vec<(&str, &str, i64)> = items
        .iter()
        .map(|line| {
            (
                &line.account[..8],
                line.fund_code.as_str(),
                line.amount.centavos(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("5-01-010", "GF", 60_000_000),
            ("5-02-030", "GF", 10_000_000),
            ("5-02-190", "SK", 8_000_000),
            ("5-04-010", "DF", 20_000_000),
        ]
    );
    let sums = totals(&items).unwrap();
    assert_eq!(sums, preview);
    let classes: Vec<_> = sums
        .classes
        .iter()
        .map(|(c, m)| (*c, m.centavos()))
        .collect();
    assert_eq!(
        classes,
        [
            (ExpenseClass::PersonalServices, 60_000_000),
            (ExpenseClass::Operating, 18_000_000),
            (ExpenseClass::CapitalOutlay, 20_000_000),
        ]
    );
    let funds: Vec<_> = sums
        .funds
        .iter()
        .map(|(f, m)| (f.split(' ').next().unwrap(), m.centavos()))
        .collect();
    assert_eq!(
        funds,
        [("GF", 70_000_000), ("SK", 8_000_000), ("DF", 20_000_000)]
    );

    let (action, values) = s.last_audit();
    assert_eq!(action, "budget.post");
    for part in ["2026-05", "98000000", "Honoraria (GF)", "Capital Outlay"] {
        assert!(values.contains(part), "{part}: {values}");
    }
    assert!(s.chain_is_intact());
}

#[test]
fn a_draft_is_edited_item_by_item_with_an_audit_entry_each() {
    let mut s = setup();
    let year = year(&s, 2027);
    let id = start(&mut s, year).unwrap();
    assert_eq!(s.last_audit().0, "budget.draft_start");
    ordinance(&mut s, id, " 2026-05 ", "").unwrap();
    assert_eq!(s.last_audit().0, "budget.draft_update");
    let entries = s.count("SELECT count(*) FROM audit_log");
    ordinance(&mut s, id, "2026-05", "").unwrap();
    assert_eq!(s.count("SELECT count(*) FROM audit_log"), entries);

    let supplies = item(&s, "5-02-030", "GF", "mooe", "100.00");
    save(&mut s, id, None, &supplies).unwrap();
    assert_eq!(s.last_audit().0, "budget.item_add");
    let travel = item(&s, "5-02-010", "GF", "mooe", "5.00");
    save(&mut s, id, None, &travel).unwrap();
    let lines = get_budget_lines(s.db.connection(), id).unwrap();
    let (travel_id, supplies_id) = (lines[0].id, lines[1].id);

    // The same account and fund only once, also when an item is changed.
    let again = item(&s, "5-02-030", "GF", "co", "1.00");
    for line in [None, Some(travel_id)] {
        let error = refused(&mut s, |s| save(s, id, line, &again));
        assert!(
            error.to_string().contains("already in the budget"),
            "{error}"
        );
    }
    // The same account in another fund is another item.
    let other_fund = item(&s, "5-02-030", "DF", "mooe", "1.00");
    save(&mut s, id, Some(travel_id), &other_fund).unwrap();
    let (action, values) = s.last_audit();
    assert_eq!(action, "budget.item_update");
    assert!(values.contains("Travelling") && values.contains("(DF)"));

    remove_budget_item(&mut s.db, &s.treasurer, id, supplies_id).unwrap();
    assert_eq!(s.last_audit().0, "budget.item_remove");
    assert_eq!(
        get_entry(s.db.connection(), id).unwrap().total,
        Money::from_centavos(100)
    );
    let error = refused(&mut s, |s| {
        remove_budget_item(&mut s.db, &s.treasurer, id, supplies_id)
    });
    assert!(error.to_string().contains("was not found"), "{error}");

    discard_draft(&mut s.db, &s.treasurer, id).unwrap();
    assert_eq!(s.last_audit().0, "budget.draft_discard");
    assert!(
        list_entries(s.db.connection(), year, BudgetKind::Annual)
            .unwrap()
            .is_empty()
    );
    assert!(s.chain_is_intact());
}

#[test]
fn what_cannot_be_posted_is_refused_and_changes_nothing() {
    let mut s = setup();
    let year = year(&s, 2027);
    let id = start(&mut s, year).unwrap();
    let error = refused(&mut s, |s| post(s, id));
    assert!(error.to_string().contains("at least one item"), "{error}");
    let supplies = item(&s, "5-02-030", "GF", "mooe", "100.00");
    save(&mut s, id, None, &supplies).unwrap();
    for (number, date, expected) in [
        ("", "2026-10-15", "it is required"),
        ("1", "", "it is required"),
        ("1", "2028-01-01", "the year before"),
        ("1", "2028-02-29", "in the future"),
    ] {
        ordinance(&mut s, id, number, date).unwrap();
        let error = refused(&mut s, |s| post(s, id));
        assert!(error.to_string().contains(expected), "{error}");
    }
    ordinance(&mut s, id, "1", "2026-10-15").unwrap();

    // An income account, an inactive one, and one deactivated after it was
    // added.
    let income = item(&s, "4-02-010", "GF", "mooe", "1.00");
    let error = refused(&mut s, |s| save(s, id, None, &income));
    assert!(
        error.to_string().contains("active expense account"),
        "{error}"
    );
    set_account_active(&mut s.db, &s.treasurer, supplies.account_id, false, s.now).unwrap();
    let error = refused(&mut s, |s| post(s, id));
    assert!(error.to_string().contains("Office Supplies"), "{error}");
    set_account_active(&mut s.db, &s.treasurer, supplies.account_id, true, s.now).unwrap();
    post(&mut s, id).unwrap();

    // Once posted there is no second one, and nothing in it changes.
    let already = refused(&mut s, |s| start(s, year));
    assert!(already.to_string().contains("already has a posted"));
    let line = get_budget_lines(s.db.connection(), id).unwrap()[0].id;
    type Change = fn(&mut Setup, i64, i64) -> StorageResult<()>;
    let changes: [Change; 5] = [
        |s, id, _| {
            let details = item(s, "5-02-010", "GF", "mooe", "1.00");
            save(s, id, None, &details)
        },
        |s, id, line| remove_budget_item(&mut s.db, &s.treasurer, id, line),
        |s, id, _| ordinance(s, id, "2", "2026-10-15"),
        |s, id, _| discard_draft(&mut s.db, &s.treasurer, id),
        |s, id, _| post(s, id),
    ];
    for change in changes {
        let error = refused(&mut s, |s| change(s, id, line));
        assert!(error.to_string().contains("already posted"), "{error}");
    }
}

#[test]
fn a_cancelled_budget_stays_readable_and_starts_a_new_draft() {
    let mut s = setup();
    let year = year(&s, 2027);
    let id = drafted(&mut s);
    let error = refused(&mut s, |s| start(s, year));
    assert!(error.to_string().contains("already has a draft"), "{error}");
    let error = refused(&mut s, |s| cancel(s, id));
    assert!(error.to_string().contains("only a posted"), "{error}");
    post(&mut s, id).unwrap();
    let error = refused(&mut s, |s| {
        copy_cancelled_budget(&mut s.db, &s.treasurer, id, s.now)
    });
    assert!(error.to_string().contains("only a cancelled"), "{error}");
    let error = refused(&mut s, |s| {
        cancel_budget(&mut s.db, &s.treasurer, id, " ", s.now)
    });
    assert!(error.to_string().contains("required"), "{error}");

    cancel(&mut s, id).unwrap();
    let (action, values) = s.last_audit();
    assert_eq!(action, "budget.cancel");
    assert!(values.contains("Wrong amount") && values.contains("98000000"));
    assert!(posted_items(s.db.connection(), year).unwrap().is_empty());
    assert!(
        refused(&mut s, |s| cancel(s, id))
            .to_string()
            .contains("only a posted")
    );
    let old = get_budget_lines(s.db.connection(), id).unwrap();
    assert_eq!(old.len(), 4);

    // The copy has the same ordinance and items. An item can take another
    // class, because nothing posted uses it now.
    let draft = copy_cancelled_budget(&mut s.db, &s.treasurer, id, s.now).unwrap();
    let copied = get_budget_lines(s.db.connection(), draft).unwrap();
    let content = |lines: &[treasurer_storage::budget::BudgetLine]| -> Vec<_> {
        lines
            .iter()
            .map(|l| (l.account.clone(), l.fund_id, l.class, l.amount))
            .collect()
    };
    assert_eq!(content(&copied), content(&old));
    let supplies = item(&s, "5-02-030", "GF", "fe", "150,000.00");
    let line = copied
        .iter()
        .find(|l| l.account.starts_with("5-02-030"))
        .unwrap()
        .id;
    save(&mut s, draft, Some(line), &supplies).unwrap();
    post(&mut s, draft).unwrap();
    let items = posted_items(s.db.connection(), year).unwrap();
    assert_eq!(
        totals(&items).unwrap().total,
        Money::from_centavos(103_000_000)
    );
    assert!(
        items
            .iter()
            .any(|l| l.class == ExpenseClass::Financial && l.amount.centavos() == 15_000_000)
    );
    assert_eq!(s.count("SELECT count(*) FROM appropriations"), 4);
    let list = list_entries(s.db.connection(), year, BudgetKind::Annual).unwrap();
    let statuses: Vec<_> = list.iter().map(|e| (e.id, e.status)).collect();
    assert_eq!(
        statuses,
        [(draft, BudgetStatus::Posted), (id, BudgetStatus::Cancelled)]
    );
    assert_eq!(get_budget_lines(s.db.connection(), id).unwrap(), old);
    assert!(s.chain_is_intact());
}

#[test]
fn years_are_separate_and_a_used_account_keeps_its_code() {
    let mut s = setup();
    let id = drafted(&mut s);
    post(&mut s, id).unwrap();
    let next = year(&s, 2028);
    let other = start(&mut s, next).unwrap();
    let details = item(&s, "5-02-030", "GF", "co", "1.00");
    save(&mut s, other, None, &details).unwrap();
    ordinance(&mut s, other, "2027-09", "2027-11-02").unwrap();
    post(&mut s, other).unwrap();
    assert_eq!(posted_items(s.db.connection(), next).unwrap().len(), 1);
    let first = year(&s, 2027);
    assert_eq!(posted_items(s.db.connection(), first).unwrap().len(), 4);
    let account = &search_accounts(s.db.connection(), "5-02-030").unwrap()[0];
    assert!(account.is_used, "its code is locked (decision 0013)");
    let unknown = refused(&mut s, |s| start(s, 99));
    assert!(unknown.to_string().contains("fiscal year"), "{unknown}");
}

#[test]
fn only_the_treasurer_changes_a_budget() {
    let mut s = setup();
    let year = year(&s, 2027);
    let id = drafted(&mut s);
    let details = item(&s, "5-02-010", "GF", "mooe", "1.00");
    let admin = s.admin;
    let line = get_budget_lines(s.db.connection(), id).unwrap()[0].id;
    let now = s.now;
    let post = treasurer_storage::budget::post_budget;
    for error in [
        refused(&mut s, |s| {
            start_annual_budget(&mut s.db, &admin, year, now).map(drop)
        }),
        refused(&mut s, |s| {
            save_budget_item(&mut s.db, &admin, id, None, &details)
        }),
        refused(&mut s, |s| remove_budget_item(&mut s.db, &admin, id, line)),
        refused(&mut s, |s| {
            save_ordinance(&mut s.db, &admin, id, &Ordinance::default(), None)
        }),
        refused(&mut s, |s| discard_draft(&mut s.db, &admin, id)),
        refused(&mut s, |s| post(&mut s.db, &admin, id, now)),
        refused(&mut s, |s| cancel_budget(&mut s.db, &admin, id, "x", now)),
        refused(&mut s, |s| {
            copy_cancelled_budget(&mut s.db, &admin, id, now).map(drop)
        }),
    ] {
        assert!(matches!(error, StorageError::PermissionDenied), "{error}");
    }
}

#[test]
fn sqlite_itself_protects_a_posted_budget() {
    let mut s = setup();
    let id = drafted(&mut s);
    // A budget cannot start posted, skip its budget items or be cancelled as
    // a draft.
    s.sqlite_refuses(
        "INSERT INTO budget_entries (fiscal_year_id, kind, ordinance_number, ordinance_date, \
         status, created_by_user_id, created_at, posted_by_user_id, posted_at) \
         VALUES (2, 'annual', '1', '2028-01-01', 'posted', 1, 'x', 1, 'x')",
        "starts as a draft",
    );
    s.sqlite_refuses(
        "UPDATE budget_entries SET status = 'posted', posted_by_user_id = 1, posted_at = 'x'",
        "not ready to post",
    );
    s.sqlite_refuses(
        "UPDATE budget_entries SET status = 'cancelled', posted_by_user_id = 1, \
         posted_at = 'x', status_reason = 'x', status_at = 'x', status_by_user_id = 1",
        "cannot be changed",
    );
    post(&mut s, id).unwrap();

    for change in [
        "ordinance_number = 'other'",
        "ordinance_date = '2026-01-01'",
        "fiscal_year_id = 2",
        "kind = 'supplemental'",
        "posted_by_user_id = 1",
        "created_at = 'other'",
        "id = 99",
        "status = 'draft', posted_by_user_id = NULL, posted_at = NULL",
    ] {
        s.sqlite_refuses(
            &format!("UPDATE budget_entries SET {change}"),
            "cannot be changed",
        );
    }
    s.sqlite_refuses("DELETE FROM budget_entries", "cannot be deleted");
    s.sqlite_refuses(
        "UPDATE budget_entry_lines SET amount_centavos = 1",
        "cannot be changed",
    );
    s.sqlite_refuses("DELETE FROM budget_entry_lines", "cannot be changed");
    s.sqlite_refuses(
        "INSERT INTO budget_entry_lines (entry_id, fund_id, account_id, expense_class, \
         amount_centavos) SELECT entry_id, 2, account_id, 'ps', 5 FROM budget_entry_lines LIMIT 1",
        "cannot be changed",
    );
    s.sqlite_refuses("DELETE FROM appropriations", "cannot be deleted");
    for change in ["fund_id = 7", "fiscal_year_id = 2", "expense_class = 'fe'"] {
        s.sqlite_refuses(
            &format!("UPDATE appropriations SET {change}"),
            "cannot be changed",
        );
    }

    // A cancelled one never comes back.
    cancel(&mut s, id).unwrap();
    s.sqlite_refuses(
        "UPDATE budget_entries SET status = 'posted', status_reason = NULL, status_at = NULL, \
         status_by_user_id = NULL",
        "cannot be changed",
    );
    s.sqlite_refuses("DELETE FROM budget_entries", "cannot be deleted");
    s.sqlite_refuses("DELETE FROM budget_entry_lines", "cannot be changed");
}

#[test]
fn a_failure_while_posting_leaves_the_draft_as_it_was() {
    let mut s = setup();
    let id = drafted(&mut s);
    s.db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER fail_late BEFORE UPDATE ON main.budget_entries \
             BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;",
        )
        .unwrap();
    refused(&mut s, |s| post(s, id));
    assert_eq!(s.count("SELECT count(*) FROM appropriations"), 0);
    s.db.connection()
        .execute_batch("DROP TRIGGER fail_late")
        .unwrap();
    post(&mut s, id).unwrap();
}

#[test]
fn a_budget_has_at_most_200_items_and_a_total_the_app_can_hold() {
    let mut s = setup();
    let year = year(&s, 2027);
    let id = start(&mut s, year).unwrap();
    let mut details = item(&s, "5-02-030", "GF", "mooe", "1.00");
    for number in 0..=MAX_BUDGET_LINES {
        let account = treasurer_core::accounts::AccountDetails {
            code: format!("9-{number}"),
            title: "Synthetic".into(),
            account_class: "expense".into(),
        };
        details.account_id = create_account(&mut s.db, &s.treasurer, &account, s.now).unwrap();
        if number < MAX_BUDGET_LINES {
            save(&mut s, id, None, &details).unwrap();
        }
    }
    let error = refused(&mut s, |s| save(s, id, None, &details));
    assert!(error.to_string().contains("at most 200 items"), "{error}");
    ordinance(&mut s, id, "1", "2027-01-01").unwrap();
    post(&mut s, id).unwrap();
    let items = posted_items(s.db.connection(), year).unwrap();
    assert_eq!(totals(&items).unwrap().total, Money::from_centavos(20_000));
}

/// A supplemental draft written with SQL, past the checks of the service.
fn supplemental(s: &Setup, date: &str, source: &str, lines: &[(&str, i64)]) -> i64 {
    let c = s.db.connection();
    c.execute(
        "INSERT INTO budget_entries (fiscal_year_id, kind, ordinance_number, ordinance_date, \
         funding_source, status, created_by_user_id, created_at) \
         VALUES ((SELECT id FROM fiscal_years WHERE year = 2027), 'supplemental', 'S', ?1, ?2, \
         'draft', 1, 'x')",
        (date, source),
    )
    .unwrap();
    let id = c.last_insert_rowid();
    for (account, centavos) in lines {
        c.execute(
            "INSERT INTO budget_entry_lines (entry_id, fund_id, account_id, expense_class, \
             amount_centavos) SELECT ?1, fund_id, account_id, expense_class, ?3 \
             FROM appropriations WHERE account_id = (SELECT id FROM accounts WHERE code = ?2)",
            (id, account, centavos),
        )
        .unwrap();
    }
    id
}

fn post_sql(id: i64) -> String {
    format!(
        "UPDATE budget_entries SET status = 'posted', posted_by_user_id = 1, posted_at = 'x' \
         WHERE id = {id}"
    )
}

fn cancel_sql(id: i64) -> String {
    format!(
        "UPDATE budget_entries SET status = 'cancelled', status_reason = 'x', status_at = 'x', \
         status_by_user_id = 1 WHERE id = {id}"
    )
}

#[test]
fn sqlite_itself_checks_supplemental_budgets() {
    let mut s = setup();
    let annual = drafted(&mut s);
    post(&mut s, annual).unwrap();
    let not_ready = "not ready to post";
    for (date, source, lines, message) in [
        // Only inside its year.
        (
            "2026-12-31",
            "new_revenue",
            vec![("5-02-030", 1)],
            not_ready,
        ),
        (
            "2028-01-01",
            "new_revenue",
            vec![("5-02-030", 1)],
            not_ready,
        ),
        // New money only adds; moved money adds up to zero.
        (
            "2027-05-01",
            "excess_collections",
            vec![("5-02-030", 2), ("5-01-010", -1)],
            not_ready,
        ),
        (
            "2027-05-01",
            "savings",
            vec![("5-02-030", 2), ("5-01-010", -1)],
            not_ready,
        ),
        (
            "2027-05-01",
            "realignment",
            vec![("5-02-030", 1)],
            not_ready,
        ),
        ("2027-05-01", "savings", vec![], not_ready),
        // 100,000.00 cannot lose 100,000.01.
        (
            "2027-05-01",
            "savings",
            vec![("5-02-030", -10_000_001), ("5-01-010", 10_000_001)],
            "below zero",
        ),
    ] {
        let id = supplemental(&s, date, source, &lines);
        s.sqlite_refuses(&post_sql(id), message);
        let c = s.db.connection();
        c.execute("DELETE FROM budget_entry_lines WHERE entry_id = ?1", [id])
            .unwrap();
        c.execute("DELETE FROM budget_entries WHERE id = ?1", [id])
            .unwrap();
    }

    // June adds 50,000.00 to supplies, and August moves 140,000.00 of it.
    let run = |sql: &str| s.db.connection().execute(sql, []).unwrap();
    let june = supplemental(&s, "2027-06-01", "new_revenue", &[("5-02-030", 5_000_000)]);
    run(&post_sql(june));
    let moved = [("5-02-030", -14_000_000), ("5-01-010", 14_000_000)];
    // In May the item still has only 100,000.00.
    let may = supplemental(&s, "2027-05-31", "savings", &moved);
    s.sqlite_refuses(&post_sql(may), "below zero");
    run(&format!(
        "UPDATE budget_entries SET ordinance_date = '2027-08-01' WHERE id = {may}"
    ));
    run(&post_sql(may));
    let total = posted_items(s.db.connection(), year(&s, 2027)).unwrap();
    assert_eq!(
        totals(&total).unwrap().total,
        Money::from_centavos(103_000_000)
    );

    // Neither the money it used nor the annual budget can be cancelled first.
    s.sqlite_refuses(&cancel_sql(june), "below zero");
    s.sqlite_refuses(&cancel_sql(annual), "a supplemental budget is posted");
    run(&cancel_sql(may));
    run(&cancel_sql(june));
    run(&cancel_sql(annual));

    // Without an annual budget there is nothing to supplement.
    let alone = supplemental(&s, "2027-06-01", "new_revenue", &[("5-02-030", 1)]);
    s.sqlite_refuses(&post_sql(alone), not_ready);
}

// ----- Supplemental budgets (M5-04) ----------------------------------------------

/// An account, a fund and centavos to add (or take out, below zero).
type Move<'a> = (&'a str, &'a str, i64);

/// The class each account has in [`ITEMS`], or MOOE.
fn class_of(account: &str) -> &'static str {
    ITEMS
        .iter()
        .find(|(code, ..)| *code == account)
        .map_or("mooe", |(_, _, class, _)| class)
}

fn change(s: &Setup, (account, fund, centavos): Move<'_>) -> BudgetItemDetails {
    BudgetItemDetails {
        reduces: centavos < 0,
        ..item(
            s,
            account,
            fund,
            class_of(account),
            &books::amount(centavos.abs()),
        )
    }
}

fn source(s: &mut Setup, id: i64, date: &str, source: FundingSource) -> StorageResult<()> {
    let ordinance = Ordinance {
        number: "S-1".into(),
        date: date.into(),
    };
    save_ordinance(&mut s.db, &s.treasurer, id, &ordinance, Some(source))
}

fn start_later(s: &mut Setup, year_id: i64) -> StorageResult<i64> {
    start_supplemental_budget(&mut s.db, &s.treasurer, year_id, s.now)
}

/// A supplemental draft of 2027.
fn draft_later(s: &mut Setup, date: &str, from: FundingSource, moves: &[Move<'_>]) -> i64 {
    let year = year(s, 2027);
    let id = start_later(s, year).unwrap();
    source(s, id, date, from).unwrap();
    for one in moves {
        let details = change(s, *one);
        save(s, id, None, &details).unwrap();
    }
    id
}

fn discard(s: &mut Setup, id: i64) {
    discard_draft(&mut s.db, &s.treasurer, id).unwrap();
}

/// The total of 2027 in centavos, and one item's amount.
fn amounts(s: &Setup, account: &str) -> (i64, Option<i64>) {
    let items = posted_items(s.db.connection(), year(s, 2027)).unwrap();
    let one = items.iter().find(|l| l.account.starts_with(account));
    (
        totals(&items).unwrap().total.centavos(),
        one.map(|l| l.amount.centavos()),
    )
}

#[test]
fn new_money_raises_the_budget_and_moved_savings_do_not() {
    // The example of the M5 plan: 980,000.00, + 50,000.00 of extra
    // collections, then 20,000.00 moved from honoraria to supplies.
    let mut s = setup();
    let annual = drafted(&mut s);
    post(&mut s, annual).unwrap();
    let extra = draft_later(
        &mut s,
        "2027-06-01",
        FundingSource::ExcessCollections,
        &[("5-02-030", "GF", 5_000_000)],
    );
    assert_eq!(amounts(&s, "5-02-030"), (98_000_000, Some(10_000_000)));
    post(&mut s, extra).unwrap();
    assert_eq!(amounts(&s, "5-02-030"), (103_000_000, Some(15_000_000)));

    let moved = draft_later(
        &mut s,
        "2027-08-01",
        FundingSource::Savings,
        &[
            ("5-01-010", "GF", -2_000_000),
            ("5-02-030", "GF", 2_000_000),
        ],
    );
    let (entry, sums) = preview_budget(s.db.connection(), moved, s.now).unwrap();
    assert_eq!(entry.kind, BudgetKind::Supplemental);
    assert_eq!(entry.source, Some(FundingSource::Savings));
    assert_eq!(
        [sums.added, sums.reduced, sums.total].map(Money::centavos),
        [2_000_000, 2_000_000, 0]
    );
    post(&mut s, moved).unwrap();
    assert_eq!(amounts(&s, "5-02-030"), (103_000_000, Some(17_000_000)));
    assert_eq!(amounts(&s, "5-01-010"), (103_000_000, Some(58_000_000)));
    let (action, values) = s.last_audit();
    assert_eq!(action, "budget.post");
    for part in ["supplemental", "Savings", "-2000000", "Honoraria (GF)"] {
        assert!(values.contains(part), "{part}: {values}");
    }

    // Cancelling gives the old amounts back, and a copy keeps everything.
    cancel(&mut s, moved).unwrap();
    assert_eq!(amounts(&s, "5-02-030"), (103_000_000, Some(15_000_000)));
    let copy = copy_cancelled_budget(&mut s.db, &s.treasurer, moved, s.now).unwrap();
    let entry = get_entry(s.db.connection(), copy).unwrap();
    assert_eq!(entry.source, Some(FundingSource::Savings));
    assert_eq!(entry.ordinance.date, "2027-08-01");
    post(&mut s, copy).unwrap();
    assert_eq!(amounts(&s, "5-02-030"), (103_000_000, Some(17_000_000)));
    let list = list_entries(s.db.connection(), year(&s, 2027), BudgetKind::Supplemental).unwrap();
    let ids: Vec<_> = list.iter().map(|e| e.id).collect();
    assert_eq!(ids, [copy, moved, extra]);
    assert!(s.chain_is_intact());
}

#[test]
fn a_supplemental_budget_that_breaks_a_rule_is_refused_and_changes_nothing() {
    use FundingSource::{ExcessCollections, NewRevenue, Realignment, Savings};
    let mut s = setup();
    let year_id = year(&s, 2027);
    let error = refused(&mut s, |s| start_later(s, year_id));
    assert!(error.to_string().contains("post the annual"), "{error}");
    let annual = drafted(&mut s);
    let details = change(&s, ("5-01-010", "GF", -1));
    let error = refused(&mut s, |s| save(s, annual, None, &details));
    assert!(error.to_string().contains("only adds"), "{error}");
    let error = refused(&mut s, |s| source(s, annual, "2026-10-15", Savings));
    assert!(error.to_string().contains("only a supplemental"), "{error}");
    post(&mut s, annual).unwrap();

    let supplies = |centavos| ("5-02-030", "GF", centavos);
    let honoraria = |centavos| ("5-01-010", "GF", centavos);
    for (date, from, moves, expected) in [
        ("2027-05-01", Savings, vec![], "at least one item"),
        (
            "2026-12-31",
            NewRevenue,
            vec![supplies(1)],
            "in the budget's year",
        ),
        (
            "2028-01-01",
            NewRevenue,
            vec![supplies(1)],
            "in the budget's year",
        ),
        ("2028-02-29", NewRevenue, vec![supplies(1)], "in the future"),
        (
            "2027-05-01",
            ExcessCollections,
            vec![supplies(2), honoraria(-1)],
            "only adds",
        ),
        (
            "2027-05-01",
            Savings,
            vec![supplies(2), honoraria(-1)],
            "₱0.02 is added and ₱0.01 is taken out",
        ),
        (
            "2027-05-01",
            Realignment,
            vec![supplies(1)],
            "add up to zero",
        ),
        (
            "2027-05-01",
            Savings,
            vec![supplies(-10_000_001), honoraria(10_000_001)],
            "Office Supplies Expenses (GF) would be below zero on 2027-05-01",
        ),
        // An item the budget does not have cannot give anything.
        (
            "2027-05-01",
            Savings,
            vec![("5-02-010", "GF", -1), supplies(1)],
            "would be below zero",
        ),
    ] {
        let id = draft_later(&mut s, date, from, &moves);
        let error = refused(&mut s, |s| post(s, id));
        assert!(error.to_string().contains(expected), "{expected}: {error}");
        discard(&mut s, id);
    }

    // One supplemental draft at a time, with a source, and an item keeps the
    // class it has in the posted budget.
    let id = start_later(&mut s, year_id).unwrap();
    let error = refused(&mut s, |s| start_later(s, year_id));
    assert!(error.to_string().contains("supplemental draft"), "{error}");
    let other_class = item(&s, "5-02-030", "GF", "co", "1.00");
    let error = refused(&mut s, |s| save(s, id, None, &other_class));
    assert!(error.to_string().contains("Choose that class"), "{error}");
    let more = change(&s, supplies(1));
    save(&mut s, id, None, &more).unwrap();
    ordinance(&mut s, id, "S-1", "2027-05-01").unwrap();
    let error = refused(&mut s, |s| post(s, id));
    assert!(error.to_string().contains("where the money"), "{error}");
    assert_eq!(amounts(&s, "5-02-030"), (98_000_000, Some(10_000_000)));
}

#[test]
fn money_already_moved_on_cannot_be_cancelled_away() {
    let mut s = setup();
    let annual = drafted(&mut s);
    post(&mut s, annual).unwrap();
    let june = draft_later(
        &mut s,
        "2027-06-01",
        FundingSource::NewRevenue,
        &[("5-02-030", "GF", 5_000_000), ("5-02-010", "GF", 700)],
    );
    post(&mut s, june).unwrap();
    let moves = [
        ("5-02-030", "GF", -14_000_000),
        ("5-01-010", "GF", 14_000_000),
    ];
    // Dated in May, the money of June is not there yet.
    let moved = draft_later(&mut s, "2027-05-31", FundingSource::Savings, &moves);
    let error = refused(&mut s, |s| post(s, moved));
    assert!(error.to_string().contains("on 2027-05-31"), "{error}");
    source(&mut s, moved, "2027-08-01", FundingSource::Savings).unwrap();
    post(&mut s, moved).unwrap();

    let error = refused(&mut s, |s| cancel(s, june));
    assert!(error.to_string().contains("on 2027-08-01"), "{error}");
    let error = refused(&mut s, |s| cancel(s, annual));
    assert!(error.to_string().contains("Cancel that one"), "{error}");
    // Newest first, each can be cancelled. Its new item leaves the budget.
    cancel(&mut s, moved).unwrap();
    cancel(&mut s, june).unwrap();
    assert_eq!(amounts(&s, "5-02-010"), (98_000_000, None));
    cancel(&mut s, annual).unwrap();
    assert_eq!(amounts(&s, "5-02-030"), (0, None));
}

/// Random budgets, checked against a second calculation that shares no code
/// with the app: whatever is accepted or refused, the totals are the sum of
/// the accepted lines, savings never change the total, and no item is below
/// zero on any date.
#[test]
fn random_supplemental_budgets_always_add_up() {
    let accounts = [
        ("5-01-010", "GF", 60_000_000),
        ("5-04-010", "DF", 20_000_000),
        ("5-02-190", "SK", 8_000_000),
        ("5-02-030", "GF", 10_000_000),
    ];
    for seed in 1..=4_u64 {
        let mut s = setup();
        let annual = drafted(&mut s);
        post(&mut s, annual).unwrap();
        let mut state = seed;
        let mut random = move |below: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % below
        };
        // Each posted budget: its id, month and change of each item.
        let mut model: Vec<(i64, u64, [i64; 4])> = Vec::new();
        let is_valid = |model: &[(i64, u64, [i64; 4])]| {
            (1..=12).all(|month| {
                (0..4).all(|item| {
                    let changes = model.iter().filter(|(_, m, _)| *m <= month);
                    accounts[item].2 + changes.map(|(.., c)| c[item]).sum::<i64>() >= 0
                })
            })
        };
        let (mut accepted, mut rejected) = (0, 0);
        for _ in 0..25 {
            let mut next = model.clone();
            let done = if !model.is_empty() && random(3) == 0 {
                let index = usize::try_from(random(model.len() as u64)).unwrap();
                let (id, ..) = next.remove(index);
                cancel(&mut s, id)
            } else {
                let month = random(12) + 1;
                let from = usize::try_from(random(4)).unwrap();
                let to = (from + 1 + usize::try_from(random(3)).unwrap()) % 4;
                let size = i64::try_from(random(16_000_000)).unwrap() + 1;
                let is_moved = random(4) != 0;
                let mut changes = [0; 4];
                changes[to] = size;
                if is_moved {
                    changes[from] = -size;
                }
                let moves: Vec<Move<'_>> = (0..4)
                    .filter(|i| changes[*i] != 0)
                    .map(|i| (accounts[i].0, accounts[i].1, changes[i]))
                    .collect();
                let source = if is_moved {
                    FundingSource::Realignment
                } else {
                    FundingSource::NewRevenue
                };
                let id = draft_later(&mut s, &format!("2027-{month:02}-15"), source, &moves);
                next.push((id, month, changes));
                let done = post(&mut s, id);
                if done.is_err() {
                    discard(&mut s, id);
                }
                done
            };
            assert_eq!(done.is_ok(), is_valid(&next), "seed {seed}: {done:?}");
            if done.is_ok() {
                model = next;
                accepted += 1;
            } else {
                rejected += 1;
            }
            let mut total = 0;
            for (index, (account, _, original)) in accounts.iter().enumerate() {
                let expected = original + model.iter().map(|(.., c)| c[index]).sum::<i64>();
                assert_eq!(amounts(&s, account).1, Some(expected), "seed {seed}");
                total += expected;
            }
            assert_eq!(amounts(&s, "5-01-010").0, total, "seed {seed}");
            // The statement agrees at the end of every month.
            for month in 1..=12 {
                let saob = saob(&s, 2027, month);
                let shown = rows(&saob.current);
                assert_eq!(shown.len(), accounts.len());
                for (index, (account, _, original)) in accounts.iter().enumerate() {
                    let until = model.iter().filter(|(_, m, _)| *m <= u64::from(month));
                    let change = until.map(|(.., c)| c[index]).sum::<i64>();
                    let row = shown.iter().find(|row| row.0.starts_with(account)).unwrap();
                    let expected = [*original, change, original + change, 0, original + change];
                    assert_eq!(row.1, expected, "seed {seed}, month {month}, {account}");
                }
            }
        }
        assert!(accepted > 3 && rejected > 0, "{accepted} and {rejected}");
        assert!(s.chain_is_intact());
    }
}

// ----- The continuing mark (M5-05) -------------------------------------------------

fn item_id(s: &Setup, account: &str) -> i64 {
    let items = posted_items(s.db.connection(), year(s, 2027)).unwrap();
    items
        .iter()
        .find(|l| l.account.starts_with(account))
        .unwrap()
        .id
}

fn mark(s: &mut Setup, item: i64, value: bool) -> StorageResult<()> {
    set_continuing(&mut s.db, &s.treasurer, item, value)
}

#[test]
fn a_marked_item_carries_over_and_an_unmarked_one_does_not() {
    let mut s = setup();
    let annual = drafted(&mut s);
    post(&mut s, annual).unwrap();
    let (first, next) = (year(&s, 2027), year(&s, 2028));
    let carried = |s: &Setup, year: i64| -> Vec<(i32, String, i64)> {
        continuing_items(s.db.connection(), year)
            .unwrap()
            .into_iter()
            .map(|c| {
                (
                    c.year,
                    c.item.account[..8].to_owned(),
                    c.item.amount.centavos(),
                )
            })
            .collect()
    };
    assert!(carried(&s, next).is_empty(), "the default is off");
    let lights = item_id(&s, "5-04-010");
    let entries = s.count("SELECT count(*) FROM audit_log");
    mark(&mut s, lights, true).unwrap();
    let (action, values) = s.last_audit();
    assert_eq!(action, "budget.continuing");
    for part in ["(DF)", "2027", "yes", "no"] {
        assert!(values.contains(part), "{part}: {values}");
    }
    mark(&mut s, lights, true).unwrap();
    assert_eq!(s.count("SELECT count(*) FROM audit_log"), entries + 1);
    assert_eq!(carried(&s, next), [(2027, "5-04-010".into(), 20_000_000)]);
    assert!(carried(&s, first).is_empty(), "not into its own year");
    // It is not part of the next year's own budget.
    assert!(posted_items(s.db.connection(), next).unwrap().is_empty());

    // It continues as long as it is marked, also past the next year.
    let now = s.now;
    treasurer_storage::fiscal_years::create_fiscal_year(&mut s.db, &s.treasurer, 2029, now)
        .unwrap();
    let third = year(&s, 2029);
    assert_eq!(carried(&s, third).len(), 1);

    // Its balance follows a supplemental budget, and nothing left is nothing
    // carried.
    let moves = [
        ("5-04-010", "DF", -20_000_000),
        ("5-02-030", "GF", 20_000_000),
    ];
    let moved = draft_later(&mut s, "2027-08-01", FundingSource::Savings, &moves);
    assert_eq!(carried(&s, next).len(), 1, "a draft counts nowhere");
    post(&mut s, moved).unwrap();
    assert!(carried(&s, next).is_empty());
    cancel(&mut s, moved).unwrap();
    assert_eq!(carried(&s, next).len(), 1);

    // The mark stays with the item when the budget is cancelled and posted
    // again, and counts only while the item is posted.
    cancel(&mut s, annual).unwrap();
    assert!(carried(&s, next).is_empty());
    let error = refused(&mut s, |s| mark(s, lights, false));
    assert!(error.to_string().contains("was not found"), "{error}");
    let copy = copy_cancelled_budget(&mut s.db, &s.treasurer, annual, s.now).unwrap();
    post(&mut s, copy).unwrap();
    assert_eq!(carried(&s, next).len(), 1);
    mark(&mut s, lights, false).unwrap();
    assert!(carried(&s, next).is_empty());

    let admin = s.admin;
    let error = refused(&mut s, |s| set_continuing(&mut s.db, &admin, lights, true));
    assert!(matches!(error, StorageError::PermissionDenied));
    let error = refused(&mut s, |s| {
        start_supplemental_budget(&mut s.db, &admin, first, now)
    });
    assert!(matches!(error, StorageError::PermissionDenied));
    assert!(s.chain_is_intact());
}

// ----- The statement (M5-06) -------------------------------------------------------

fn saob(s: &Setup, of: i32, month: u32) -> Saob {
    get_saob(s.db.connection(), year(s, of), month).unwrap()
}

fn centavos(a: &treasurer_storage::saob::SaobAmounts) -> [i64; 5] {
    [
        a.original,
        a.supplemental,
        a.total,
        a.obligations,
        a.balance,
    ]
    .map(treasurer_core::Money::centavos)
}

/// Each item and its amounts in centavos: original, supplemental, total,
/// obligations and balance.
fn rows(part: &SaobPart) -> Vec<(String, [i64; 5])> {
    part.classes
        .iter()
        .flat_map(|class| &class.lines)
        .map(|line| {
            let name = format!("{} {} {}", &line.account[..8], line.fund_code, line.year);
            (name, centavos(&line.amounts))
        })
        .collect()
}

/// The example in the approved M5 plan, worked by hand there.
#[test]
fn the_statement_matches_the_example_in_the_plan() {
    let mut s = setup();
    let annual = drafted(&mut s);
    let none = saob(&s, 2027, 12);
    assert!(none.current.classes.is_empty(), "a draft counts nowhere");
    assert_eq!(centavos(&none.total), [0; 5]);
    post(&mut s, annual).unwrap();
    let extra = [("5-02-030", "GF", 5_000_000)];
    let extra = draft_later(
        &mut s,
        "2027-05-31",
        FundingSource::ExcessCollections,
        &extra,
    );
    post(&mut s, extra).unwrap();
    let moves = [
        ("5-01-010", "GF", -2_000_000),
        ("5-02-030", "GF", 2_000_000),
    ];
    let saved = draft_later(&mut s, "2027-06-01", FundingSource::Savings, &moves);
    post(&mut s, saved).unwrap();
    let lights = item_id(&s, "5-04-010");
    mark(&mut s, lights, true).unwrap();
    // A draft and a cancelled budget are left out.
    let lost = [("5-02-190", "SK", 100)];
    let lost = draft_later(&mut s, "2027-06-02", FundingSource::NewRevenue, &lost);
    assert_eq!(saob(&s, 2027, 12).total.total.centavos(), 103_000_000);
    post(&mut s, lost).unwrap();
    assert_eq!(saob(&s, 2027, 12).total.total.centavos(), 103_000_100);
    cancel(&mut s, lost).unwrap();

    let same = |amount: i64| [amount, 0, amount, 0, amount];
    let december = saob(&s, 2027, 12);
    assert_eq!(december.as_of.to_string(), "2027-12-31");
    assert_eq!(
        rows(&december.current),
        [
            (
                "5-01-010 GF 2027".into(),
                [60_000_000, -2_000_000, 58_000_000, 0, 58_000_000]
            ),
            (
                "5-02-030 GF 2027".into(),
                [10_000_000, 7_000_000, 17_000_000, 0, 17_000_000]
            ),
            ("5-02-190 SK 2027".into(), same(8_000_000)),
            ("5-04-010 DF 2027".into(), same(20_000_000)),
        ]
    );
    let subtotals: Vec<_> = december
        .current
        .classes
        .iter()
        .map(|class| (class.class.key(), centavos(&class.subtotal)))
        .collect();
    assert_eq!(
        subtotals,
        [
            ("ps", [60_000_000, -2_000_000, 58_000_000, 0, 58_000_000]),
            ("mooe", [18_000_000, 7_000_000, 25_000_000, 0, 25_000_000]),
            ("co", same(20_000_000)),
        ]
    );
    let total = [98_000_000, 5_000_000, 103_000_000, 0, 103_000_000];
    assert_eq!(centavos(&december.current.total), total);
    assert_eq!(centavos(&december.total), total);
    assert!(
        december.continuing.classes.is_empty(),
        "not in its own year"
    );

    // It agrees with the Budget tab.
    let items = posted_items(s.db.connection(), year(&s, 2027)).unwrap();
    assert_eq!(totals(&items).unwrap().total, december.total.total);

    // Each ordinance counts from its date, also on the last day of a month.
    let changes = [(4, 0), (5, 5_000_000), (6, 5_000_000)];
    for (month, change) in changes {
        assert_eq!(centavos(&saob(&s, 2027, month).total)[1], change);
    }
    let honoraria = |month| rows(&saob(&s, 2027, month).current)[0].1[1];
    assert_eq!((honoraria(5), honoraria(6)), (0, -2_000_000));
    let february = get_saob(s.db.connection(), year(&s, 2028), 2).unwrap();
    assert_eq!(february.as_of.to_string(), "2028-02-29", "a leap year");

    // Next year: only the street lights are left. The other 830,000.00 lapses.
    for month in [1, 12] {
        let next = saob(&s, 2028, month);
        assert!(next.current.classes.is_empty());
        assert_eq!(
            rows(&next.continuing),
            [("5-04-010 DF 2027".into(), same(20_000_000))]
        );
        assert_eq!(centavos(&next.total), same(20_000_000));
        let carried = continuing_items(s.db.connection(), year(&s, 2028)).unwrap();
        assert_eq!(carried[0].item.amount, next.continuing.total.balance);
    }

    // Reading it changes nothing, and there is no other month or year.
    let entries = s.count("SELECT count(*) FROM audit_log");
    for (year_id, month) in [(year(&s, 2027), 0), (year(&s, 2027), 13), (0, 1)] {
        let error = get_saob(s.db.connection(), year_id, month).unwrap_err();
        assert!(matches!(error, StorageError::RecordNotFound { .. }));
    }
    assert_eq!(s.count("SELECT count(*) FROM audit_log"), entries);
}

#[test]
fn an_item_added_later_or_emptied_stays_traceable() {
    let mut s = setup();
    let annual = drafted(&mut s);
    post(&mut s, annual).unwrap();
    let moves = [
        ("5-04-010", "DF", -20_000_000),
        ("5-02-070", "GF", 20_000_000),
    ];
    let id = draft_later(&mut s, "2027-03-31", FundingSource::Savings, &moves);
    post(&mut s, id).unwrap();
    let lights = item_id(&s, "5-04-010");
    mark(&mut s, lights, true).unwrap();
    let find = |month: u32, name: &str| {
        rows(&saob(&s, 2027, month).current)
            .into_iter()
            .find(|row| row.0.starts_with(name))
            .map(|row| row.1)
    };
    assert_eq!(find(2, "5-02-070"), None);
    assert_eq!(
        find(3, "5-02-070"),
        Some([0, 20_000_000, 20_000_000, 0, 20_000_000])
    );
    assert_eq!(
        find(3, "5-04-010"),
        Some([20_000_000, -20_000_000, 0, 0, 0])
    );
    // Nothing is left of it to continue, though it is marked.
    assert!(saob(&s, 2028, 1).continuing.classes.is_empty());
}
