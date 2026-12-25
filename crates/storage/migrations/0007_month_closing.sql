-- Migration 0007: closing and reopening months (task M3-07, decision 0018).
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- A month is closed by a month_closings row with its balances, and then its
-- accounting period changes to closed. The triggers below make SQLite itself
-- refuse to post, cancel or change anything dated in a closed month.
--
-- No existing table changes. New triggers protect closed months in them.

-- One row each time a month is closed. Reopening fills in the last three
-- columns, and closing again adds a new row, so every closing stays on
-- record.
CREATE TABLE month_closings (
    id                   INTEGER PRIMARY KEY,
    period_id            INTEGER NOT NULL REFERENCES accounting_periods (id),
    -- The names on the printed cashbook.
    barangay_name        TEXT NOT NULL CHECK (length(trim(barangay_name)) > 0),
    municipality         TEXT NOT NULL,
    province             TEXT NOT NULL,
    treasurer_name       TEXT NOT NULL CHECK (length(trim(treasurer_name)) > 0),
    closed_by_user_id    INTEGER NOT NULL REFERENCES users (id),
    closed_at            TEXT NOT NULL,
    reopened_by_user_id  INTEGER REFERENCES users (id),
    reopened_at          TEXT,
    reopen_reason        TEXT CHECK (length(trim(reopen_reason)) > 0),
    CHECK ((reopened_at IS NULL) = (reopened_by_user_id IS NULL)),
    CHECK ((reopened_at IS NULL) = (reopen_reason IS NULL))
) STRICT;

-- A month has at most one closing in effect.
CREATE UNIQUE INDEX month_closings_in_effect ON month_closings (period_id)
    WHERE reopened_at IS NULL;

-- The closing balance of each cashbook. The next month opens with it.
CREATE TABLE month_closing_balances (
    id                INTEGER PRIMARY KEY,
    closing_id        INTEGER NOT NULL REFERENCES month_closings (id),
    -- NULL for cash in treasury.
    bank_account_id   INTEGER REFERENCES bank_accounts (id),
    -- The bank account as printed; empty for cash in treasury.
    bank_name         TEXT NOT NULL,
    branch            TEXT NOT NULL,
    account_name      TEXT NOT NULL,
    account_number    TEXT NOT NULL,
    balance_centavos  INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX month_closing_balances_once
    ON month_closing_balances (closing_id, coalesce(bank_account_id, 0));

-- ----- Protection of closings --------------------------------------------------

-- Months close in order from the start month, with none left out.
CREATE TRIGGER month_closings_in_order
BEFORE INSERT ON month_closings
WHEN NEW.reopened_at IS NOT NULL
    OR (SELECT start_date FROM accounting_periods WHERE id = NEW.period_id) IS NOT coalesce(
        (SELECT date(max(p.end_date), '+1 day')
            FROM month_closings c JOIN accounting_periods p ON p.id = c.period_id
            WHERE c.reopened_at IS NULL),
        (SELECT start_date FROM opening_balances)
    )
BEGIN
    SELECT RAISE(ABORT, 'months are closed in order');
END;

-- Every receipt of the month is in a posted RCD first.
CREATE TRIGGER month_closings_all_reported
BEFORE INSERT ON month_closings
WHEN EXISTS (
    SELECT 1 FROM official_receipts r
    WHERE r.status <> 'replaced'
        AND r.receipt_date <= (SELECT end_date FROM accounting_periods WHERE id = NEW.period_id)
        AND NOT EXISTS (
            SELECT 1 FROM rcd_receipts x JOIN rcds d ON d.id = x.rcd_id
            WHERE x.receipt_id = r.id AND d.status = 'posted'
        )
)
BEGIN
    SELECT RAISE(ABORT, 'a receipt of the month is not in an RCD');
END;

CREATE TRIGGER month_closings_no_delete
BEFORE DELETE ON month_closings
BEGIN
    SELECT RAISE(ABORT, 'month closings cannot be deleted');
END;

-- A closing can only be reopened, once, and only the newest one.
CREATE TRIGGER month_closings_final
BEFORE UPDATE ON month_closings
WHEN OLD.reopened_at IS NOT NULL
    OR NEW.reopened_at IS NULL
    OR NEW.id IS NOT OLD.id
    OR NEW.period_id IS NOT OLD.period_id
    OR NEW.barangay_name IS NOT OLD.barangay_name
    OR NEW.municipality IS NOT OLD.municipality
    OR NEW.province IS NOT OLD.province
    OR NEW.treasurer_name IS NOT OLD.treasurer_name
    OR NEW.closed_by_user_id IS NOT OLD.closed_by_user_id
    OR NEW.closed_at IS NOT OLD.closed_at
BEGIN
    SELECT RAISE(ABORT, 'month closings cannot be changed');
END;

CREATE TRIGGER month_closings_newest_reopened
BEFORE UPDATE ON month_closings
WHEN EXISTS (
    SELECT 1 FROM month_closings c JOIN accounting_periods p ON p.id = c.period_id
    WHERE c.reopened_at IS NULL
        AND p.start_date > (SELECT start_date FROM accounting_periods WHERE id = OLD.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'only the newest closed month can be reopened');
END;

-- Balances are written before the period closes, and never change.
CREATE TRIGGER month_closing_balances_before_close
BEFORE INSERT ON month_closing_balances
WHEN NOT EXISTS (
    SELECT 1 FROM month_closings c JOIN accounting_periods p ON p.id = c.period_id
    WHERE c.id = NEW.closing_id AND c.reopened_at IS NULL AND p.status = 'open'
)
BEGIN
    SELECT RAISE(ABORT, 'the month closing is complete');
END;

CREATE TRIGGER month_closing_balances_no_update BEFORE UPDATE ON month_closing_balances
BEGIN SELECT RAISE(ABORT, 'month closings cannot be changed'); END;
CREATE TRIGGER month_closing_balances_no_delete BEFORE DELETE ON month_closing_balances
BEGIN SELECT RAISE(ABORT, 'month closings cannot be deleted'); END;

-- ----- Protection of accounting periods ----------------------------------------

-- A period is closed exactly while it has a closing in effect, with the cash
-- in treasury balance and one for every bank account. Nothing else in a
-- period ever changes.
CREATE TRIGGER accounting_periods_closed_by_closing
BEFORE UPDATE ON accounting_periods
WHEN NEW.id IS NOT OLD.id
    OR NEW.fiscal_year_id IS NOT OLD.fiscal_year_id
    OR NEW.month IS NOT OLD.month
    OR NEW.start_date IS NOT OLD.start_date
    OR NEW.end_date IS NOT OLD.end_date
    OR (NEW.status = 'closed') IS NOT EXISTS (
        SELECT 1 FROM month_closings c
        WHERE c.period_id = OLD.id AND c.reopened_at IS NULL
            AND (SELECT count(*) FROM month_closing_balances WHERE closing_id = c.id)
                = 1 + (SELECT count(*) FROM bank_accounts)
    )
BEGIN
    SELECT RAISE(ABORT, 'a month is closed and reopened only with its closing record');
END;

CREATE TRIGGER accounting_periods_no_delete
BEFORE DELETE ON accounting_periods
BEGIN
    SELECT RAISE(ABORT, 'accounting periods cannot be deleted');
END;

-- ----- Protection of closed months ---------------------------------------------

CREATE TRIGGER official_receipts_closed_insert
BEFORE INSERT ON official_receipts
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (NEW.receipt_date BETWEEN start_date AND end_date OR id = NEW.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER official_receipts_closed_update
BEFORE UPDATE ON official_receipts
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (OLD.receipt_date BETWEEN start_date AND end_date OR id = OLD.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER rcds_closed_insert
BEFORE INSERT ON rcds
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (NEW.to_date BETWEEN start_date AND end_date OR id = NEW.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER rcds_closed_update
BEFORE UPDATE ON rcds
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (OLD.to_date BETWEEN start_date AND end_date OR id = OLD.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER deposits_closed_insert
BEFORE INSERT ON deposits
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (NEW.deposit_date BETWEEN start_date AND end_date OR id = NEW.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER deposits_closed_update
BEFORE UPDATE ON deposits
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (OLD.deposit_date BETWEEN start_date AND end_date OR id = OLD.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER bank_credits_closed_insert
BEFORE INSERT ON bank_credits
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (NEW.credit_date BETWEEN start_date AND end_date OR id = NEW.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER bank_credits_closed_update
BEFORE UPDATE ON bank_credits
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (OLD.credit_date BETWEEN start_date AND end_date OR id = OLD.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

-- The opening balances are fixed once the start month is closed.
CREATE TRIGGER opening_balances_closed
BEFORE UPDATE ON opening_balances
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND ((SELECT start_date FROM opening_balances) BETWEEN start_date AND end_date)
)
BEGIN
    SELECT RAISE(ABORT, 'the start month is closed');
END;

CREATE TRIGGER opening_cash_items_closed_insert
BEFORE INSERT ON opening_cash_items
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND ((SELECT start_date FROM opening_balances) BETWEEN start_date AND end_date)
)
BEGIN
    SELECT RAISE(ABORT, 'the start month is closed');
END;

CREATE TRIGGER opening_cash_items_closed_update
BEFORE UPDATE ON opening_cash_items
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND ((SELECT start_date FROM opening_balances) BETWEEN start_date AND end_date)
)
BEGIN
    SELECT RAISE(ABORT, 'the start month is closed');
END;

CREATE TRIGGER bank_accounts_opening_closed_insert
BEFORE INSERT ON bank_accounts
WHEN NEW.opening_centavos <> 0 AND EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND ((SELECT start_date FROM opening_balances) BETWEEN start_date AND end_date)
)
BEGIN
    SELECT RAISE(ABORT, 'the start month is closed');
END;

CREATE TRIGGER bank_accounts_opening_closed_update
BEFORE UPDATE ON bank_accounts
WHEN NEW.opening_centavos IS NOT OLD.opening_centavos AND EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND ((SELECT start_date FROM opening_balances) BETWEEN start_date AND end_date)
)
BEGIN
    SELECT RAISE(ABORT, 'the start month is closed');
END;
