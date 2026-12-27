-- Migration 0008: budgets (tasks M5-01 to M5-05, decision 0020).
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- An annual or supplemental budget is a budget_entries row with its lines. It
-- starts as a draft, which can be edited and removed and counts nowhere. Once
-- posted it is final: the triggers below make SQLite itself refuse to delete
-- or change it, except to cancel it.
--
-- No existing table changes.

-- One budget item: a fund and an expense account in one fiscal year.
-- Disbursement vouchers (M6) will refer to these rows. An item has no amount
-- here: its amount is the sum of its posted lines.
CREATE TABLE appropriations (
    id              INTEGER PRIMARY KEY,
    fiscal_year_id  INTEGER NOT NULL REFERENCES fiscal_years (id),
    fund_id         INTEGER NOT NULL REFERENCES funds (id),
    account_id      INTEGER NOT NULL REFERENCES accounts (id),
    -- Personal Services, MOOE, Financial Expenses, Capital Outlay.
    expense_class   TEXT NOT NULL CHECK (expense_class IN ('ps', 'mooe', 'fe', 'co')),
    -- 1: what is left at year end continues into the next year.
    is_continuing   INTEGER NOT NULL DEFAULT 0 CHECK (is_continuing IN (0, 1)),
    created_at      TEXT NOT NULL,
    UNIQUE (fiscal_year_id, fund_id, account_id)
) STRICT;

CREATE INDEX appropriations_fund ON appropriations (fund_id);
CREATE INDEX appropriations_account ON appropriations (account_id);

CREATE TABLE budget_entries (
    id                  INTEGER PRIMARY KEY,
    fiscal_year_id      INTEGER NOT NULL REFERENCES fiscal_years (id),
    kind                TEXT NOT NULL CHECK (kind IN ('annual', 'supplemental')),
    -- A draft may still lack its ordinance. A supplemental budget counts from
    -- its ordinance date, an annual one from the first day of its year.
    ordinance_number    TEXT NOT NULL,
    ordinance_date      TEXT CHECK (ordinance_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    funding_source      TEXT CHECK (funding_source IN ('new_revenue', 'excess_collections', 'savings', 'realignment')),
    status              TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'cancelled')),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    posted_by_user_id   INTEGER REFERENCES users (id),
    posted_at           TEXT,
    status_reason       TEXT CHECK (length(trim(status_reason)) > 0),
    status_at           TEXT,
    status_by_user_id   INTEGER REFERENCES users (id),
    CHECK (kind = 'supplemental' OR funding_source IS NULL),
    CHECK (status = 'draft' OR (
        length(trim(ordinance_number)) > 0
        AND ordinance_date IS NOT NULL
        AND (kind = 'annual' OR funding_source IS NOT NULL)
    )),
    CHECK ((status = 'draft') = (posted_at IS NULL)),
    CHECK ((posted_at IS NULL) = (posted_by_user_id IS NULL)),
    CHECK ((status = 'cancelled') = (status_reason IS NOT NULL)),
    CHECK ((status_reason IS NULL) = (status_at IS NULL)),
    CHECK ((status_reason IS NULL) = (status_by_user_id IS NULL))
) STRICT;

-- A year has at most one posted annual budget, and one draft of each kind.
CREATE UNIQUE INDEX budget_entries_one_annual ON budget_entries (fiscal_year_id)
    WHERE kind = 'annual' AND status = 'posted';
CREATE UNIQUE INDEX budget_entries_one_draft ON budget_entries (fiscal_year_id, kind)
    WHERE status = 'draft';

CREATE TABLE budget_entry_lines (
    id               INTEGER PRIMARY KEY,
    entry_id         INTEGER NOT NULL REFERENCES budget_entries (id),
    fund_id          INTEGER NOT NULL REFERENCES funds (id),
    account_id       INTEGER NOT NULL REFERENCES accounts (id),
    expense_class    TEXT NOT NULL CHECK (expense_class IN ('ps', 'mooe', 'fe', 'co')),
    -- Below zero only where a supplemental budget reduces an item.
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos <> 0),
    UNIQUE (entry_id, fund_id, account_id)
) STRICT;

CREATE INDEX budget_entry_lines_item ON budget_entry_lines (account_id, fund_id);
CREATE INDEX budget_entry_lines_fund ON budget_entry_lines (fund_id);

-- ----- Protection of budget items ------------------------------------------------

CREATE TRIGGER appropriations_no_delete
BEFORE DELETE ON appropriations
BEGIN
    SELECT RAISE(ABORT, 'budget items cannot be deleted');
END;

-- Only the continuing mark changes, and the class while nothing posted uses it.
CREATE TRIGGER appropriations_fixed
BEFORE UPDATE ON appropriations
WHEN NEW.id IS NOT OLD.id
    OR NEW.fiscal_year_id IS NOT OLD.fiscal_year_id
    OR NEW.fund_id IS NOT OLD.fund_id
    OR NEW.account_id IS NOT OLD.account_id
    OR NEW.created_at IS NOT OLD.created_at
    OR (NEW.expense_class IS NOT OLD.expense_class AND EXISTS (
        SELECT 1 FROM budget_entry_lines l JOIN budget_entries e ON e.id = l.entry_id
        WHERE e.status = 'posted' AND e.fiscal_year_id = OLD.fiscal_year_id
            AND l.fund_id = OLD.fund_id AND l.account_id = OLD.account_id
    ))
BEGIN
    SELECT RAISE(ABORT, 'budget items cannot be changed');
END;

-- ----- Protection of budgets -----------------------------------------------------

CREATE TRIGGER budget_entries_start_as_draft
BEFORE INSERT ON budget_entries
WHEN NEW.status <> 'draft'
BEGIN
    SELECT RAISE(ABORT, 'a budget starts as a draft');
END;

CREATE TRIGGER budget_entries_no_delete
BEFORE DELETE ON budget_entries
WHEN OLD.status <> 'draft'
BEGIN
    SELECT RAISE(ABORT, 'budgets cannot be deleted');
END;

-- A draft is edited or posted, a posted budget is only cancelled, and a
-- cancelled one never changes.
CREATE TRIGGER budget_entries_final
BEFORE UPDATE ON budget_entries
WHEN NEW.id IS NOT OLD.id
    OR NEW.fiscal_year_id IS NOT OLD.fiscal_year_id
    OR NEW.kind IS NOT OLD.kind
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
    OR (OLD.status = 'draft' AND NEW.status = 'cancelled')
    OR (OLD.status <> 'draft' AND (
        OLD.status <> 'posted'
        OR NEW.status <> 'cancelled'
        OR NEW.ordinance_number IS NOT OLD.ordinance_number
        OR NEW.ordinance_date IS NOT OLD.ordinance_date
        OR NEW.funding_source IS NOT OLD.funding_source
        OR NEW.posted_by_user_id IS NOT OLD.posted_by_user_id
        OR NEW.posted_at IS NOT OLD.posted_at
    ))
BEGIN
    SELECT RAISE(ABORT, 'budgets cannot be changed');
END;

-- What a budget needs before it is posted: lines, each with its budget item.
-- An annual budget only adds. A supplemental one follows the posted annual
-- budget, inside its year; new money only adds, and moved money adds up to zero.
CREATE TRIGGER budget_entries_ready
BEFORE UPDATE ON budget_entries
WHEN OLD.status = 'draft' AND NEW.status = 'posted' AND (
    NOT EXISTS (SELECT 1 FROM budget_entry_lines WHERE entry_id = OLD.id)
    OR EXISTS (
        SELECT 1 FROM budget_entry_lines l
        WHERE l.entry_id = OLD.id AND NOT EXISTS (
            SELECT 1 FROM appropriations a
            WHERE a.fiscal_year_id = OLD.fiscal_year_id AND a.fund_id = l.fund_id
                AND a.account_id = l.account_id AND a.expense_class = l.expense_class
        )
    )
    OR NEW.ordinance_date > (SELECT end_date FROM fiscal_years WHERE id = OLD.fiscal_year_id)
    OR (coalesce(NEW.funding_source, '') NOT IN ('savings', 'realignment') AND EXISTS (
        SELECT 1 FROM budget_entry_lines WHERE entry_id = OLD.id AND amount_centavos < 0
    ))
    OR (NEW.funding_source IN ('savings', 'realignment') AND (
        SELECT sum(amount_centavos) FROM budget_entry_lines WHERE entry_id = OLD.id
    ) <> 0)
    OR (OLD.kind = 'supplemental' AND (
        NEW.ordinance_date < (SELECT start_date FROM fiscal_years WHERE id = OLD.fiscal_year_id)
        OR NOT EXISTS (
            SELECT 1 FROM budget_entries
            WHERE fiscal_year_id = OLD.fiscal_year_id AND kind = 'annual' AND status = 'posted'
        )
    ))
)
BEGIN
    SELECT RAISE(ABORT, 'the budget is not ready to post');
END;

CREATE TRIGGER budget_entries_annual_needed
BEFORE UPDATE ON budget_entries
WHEN OLD.kind = 'annual' AND OLD.status = 'posted' AND EXISTS (
    SELECT 1 FROM budget_entries
    WHERE fiscal_year_id = OLD.fiscal_year_id AND kind = 'supplemental' AND status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'a supplemental budget is posted');
END;

-- No budget item is below zero on any date, counting each supplemental budget
-- from its ordinance date.
CREATE TRIGGER budget_entries_never_below_zero
AFTER UPDATE OF status ON budget_entries
WHEN OLD.kind = 'supplemental' AND NEW.status IS NOT OLD.status AND EXISTS (
    SELECT 1
    FROM budget_entry_lines l JOIN budget_entries e ON e.id = l.entry_id
    WHERE e.fiscal_year_id = OLD.fiscal_year_id AND e.status = 'posted'
        AND e.kind = 'supplemental' AND l.amount_centavos < 0
        AND (
            SELECT sum(l2.amount_centavos)
            FROM budget_entry_lines l2 JOIN budget_entries e2 ON e2.id = l2.entry_id
            WHERE l2.account_id = l.account_id AND l2.fund_id = l.fund_id
                AND e2.fiscal_year_id = OLD.fiscal_year_id AND e2.status = 'posted'
                AND (e2.kind = 'annual' OR e2.ordinance_date <= e.ordinance_date)
        ) < 0
)
BEGIN
    SELECT RAISE(ABORT, 'a budget item would be below zero');
END;

-- Lines change only while their budget is a draft.
CREATE TRIGGER budget_entry_lines_draft_insert
BEFORE INSERT ON budget_entry_lines
WHEN (SELECT status FROM budget_entries WHERE id = NEW.entry_id) IS NOT 'draft'
BEGIN
    SELECT RAISE(ABORT, 'budgets cannot be changed');
END;

CREATE TRIGGER budget_entry_lines_draft_update
BEFORE UPDATE ON budget_entry_lines
WHEN NEW.entry_id IS NOT OLD.entry_id
    OR (SELECT status FROM budget_entries WHERE id = OLD.entry_id) IS NOT 'draft'
BEGIN
    SELECT RAISE(ABORT, 'budgets cannot be changed');
END;

CREATE TRIGGER budget_entry_lines_draft_delete
BEFORE DELETE ON budget_entry_lines
WHEN (SELECT status FROM budget_entries WHERE id = OLD.entry_id) IS NOT 'draft'
BEGIN
    SELECT RAISE(ABORT, 'budgets cannot be changed');
END;
