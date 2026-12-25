-- Migration 0005: bank accounts, opening balances and deposits (tasks M3-01
-- to M3-04, decision 0017).
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- A posted deposit is final: the triggers below make SQLite itself refuse to
-- delete or change one, except to cancel it, and refuse to deposit the same
-- money twice.
--
-- No existing table changes. New triggers protect deposited RCDs and the
-- start month.

CREATE TABLE bank_accounts (
    id                  INTEGER PRIMARY KEY,
    bank_name           TEXT NOT NULL CHECK (length(trim(bank_name)) > 0),
    branch              TEXT NOT NULL,
    account_name        TEXT NOT NULL CHECK (length(trim(account_name)) > 0),
    account_number      TEXT NOT NULL CHECK (length(trim(account_number)) > 0),
    -- Its balance on the first day of the start month.
    opening_centavos    INTEGER NOT NULL DEFAULT 0 CHECK (opening_centavos >= 0),
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
) STRICT;

CREATE UNIQUE INDEX bank_accounts_number
    ON bank_accounts (bank_name COLLATE NOCASE, account_number COLLATE NOCASE);

-- One row: the first day of the first month in the cashbooks.
CREATE TABLE opening_balances (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    start_date          TEXT NOT NULL CHECK (start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-01'),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
) STRICT;

-- Cash and checks on hand, not yet deposited, at the start. A correction
-- marks the old lines as replaced, so a cancelled deposit stays readable.
CREATE TABLE opening_cash_items (
    id                  INTEGER PRIMARY KEY,
    description         TEXT NOT NULL CHECK (length(trim(description)) > 0),
    form                TEXT NOT NULL CHECK (form IN ('cash', 'check')),
    amount_centavos     INTEGER NOT NULL CHECK (amount_centavos > 0),
    -- The start date it was saved with, so a deposit of it never changes.
    start_date          TEXT NOT NULL CHECK (start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-01'),
    replaced_at         TEXT,
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL
) STRICT;

CREATE TABLE deposits (
    id                  INTEGER PRIMARY KEY,
    deposit_date        TEXT NOT NULL CHECK (deposit_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    period_id           INTEGER NOT NULL REFERENCES accounting_periods (id),
    bank_account_id     INTEGER NOT NULL REFERENCES bank_accounts (id),
    reference           TEXT NOT NULL CHECK (length(trim(reference)) > 0),
    item_count          INTEGER NOT NULL CHECK (item_count >= 1),
    total_centavos      INTEGER NOT NULL CHECK (total_centavos > 0),
    status              TEXT NOT NULL CHECK (status IN ('posted', 'cancelled')),
    status_reason       TEXT CHECK (length(trim(status_reason)) > 0),
    status_at           TEXT,
    status_by_user_id   INTEGER REFERENCES users (id),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    CHECK ((status = 'posted') = (status_reason IS NULL)),
    CHECK ((status_reason IS NULL) = (status_at IS NULL)),
    CHECK ((status_reason IS NULL) = (status_by_user_id IS NULL))
) STRICT;

CREATE INDEX deposits_date ON deposits (deposit_date);
CREATE INDEX deposits_bank_account ON deposits (bank_account_id);

-- What each deposit covers: all the cash or all the checks of one RCD, or
-- one line of the money on hand at the start.
CREATE TABLE deposit_items (
    id                    INTEGER PRIMARY KEY,
    deposit_id            INTEGER NOT NULL REFERENCES deposits (id),
    rcd_id                INTEGER REFERENCES rcds (id),
    opening_cash_item_id  INTEGER REFERENCES opening_cash_items (id),
    form                  TEXT NOT NULL CHECK (form IN ('cash', 'check')),
    amount_centavos       INTEGER NOT NULL CHECK (amount_centavos > 0),
    CHECK ((rcd_id IS NULL) <> (opening_cash_item_id IS NULL))
) STRICT;

CREATE INDEX deposit_items_deposit ON deposit_items (deposit_id);
CREATE INDEX deposit_items_rcd ON deposit_items (rcd_id);
CREATE INDEX deposit_items_opening ON deposit_items (opening_cash_item_id);

-- ----- Protection of bank accounts ---------------------------------------------

CREATE TRIGGER bank_accounts_no_delete
BEFORE DELETE ON bank_accounts
BEGIN
    SELECT RAISE(ABORT, 'bank accounts cannot be deleted');
END;

CREATE TRIGGER bank_accounts_used
BEFORE UPDATE ON bank_accounts
WHEN (NEW.id IS NOT OLD.id
    OR NEW.bank_name IS NOT OLD.bank_name
    OR NEW.account_number IS NOT OLD.account_number)
    AND (OLD.opening_centavos <> 0
        OR EXISTS (SELECT 1 FROM deposits WHERE bank_account_id = OLD.id))
BEGIN
    SELECT RAISE(ABORT, 'the bank account is used');
END;

-- ----- Protection of opening balances ------------------------------------------

CREATE TRIGGER opening_balances_no_delete
BEFORE DELETE ON opening_balances
BEGIN
    SELECT RAISE(ABORT, 'opening balances cannot be deleted');
END;

CREATE TRIGGER opening_cash_items_no_delete
BEFORE DELETE ON opening_cash_items
BEGIN
    SELECT RAISE(ABORT, 'opening balances cannot be deleted');
END;

-- A line can only be marked as replaced, once.
CREATE TRIGGER opening_cash_items_final
BEFORE UPDATE ON opening_cash_items
WHEN OLD.replaced_at IS NOT NULL
    OR NEW.replaced_at IS NULL
    OR NEW.id IS NOT OLD.id
    OR NEW.description IS NOT OLD.description
    OR NEW.form IS NOT OLD.form
    OR NEW.amount_centavos IS NOT OLD.amount_centavos
    OR NEW.start_date IS NOT OLD.start_date
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'opening balance lines cannot be changed');
END;

-- Nothing in the opening balances changes while a posted deposit uses them.
CREATE TRIGGER opening_balances_locked
BEFORE UPDATE ON opening_balances
WHEN EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.opening_cash_item_id IS NOT NULL AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'a posted deposit uses the opening balances');
END;

CREATE TRIGGER opening_cash_items_locked_insert
BEFORE INSERT ON opening_cash_items
WHEN EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.opening_cash_item_id IS NOT NULL AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'a posted deposit uses the opening balances');
END;

CREATE TRIGGER opening_cash_items_locked_update
BEFORE UPDATE ON opening_cash_items
WHEN EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.opening_cash_item_id IS NOT NULL AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'a posted deposit uses the opening balances');
END;

CREATE TRIGGER bank_accounts_opening_locked_insert
BEFORE INSERT ON bank_accounts
WHEN NEW.opening_centavos <> 0 AND EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.opening_cash_item_id IS NOT NULL AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'a posted deposit uses the opening balances');
END;

CREATE TRIGGER bank_accounts_opening_locked_update
BEFORE UPDATE ON bank_accounts
WHEN NEW.opening_centavos IS NOT OLD.opening_centavos AND EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.opening_cash_item_id IS NOT NULL AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'a posted deposit uses the opening balances');
END;

-- The start is never after a receipt in effect, and nothing is recorded
-- before it.
CREATE TRIGGER opening_balances_start_insert
BEFORE INSERT ON opening_balances
WHEN NEW.start_date > (SELECT min(receipt_date) FROM official_receipts WHERE status <> 'replaced')
BEGIN
    SELECT RAISE(ABORT, 'a receipt is dated before the start month');
END;

CREATE TRIGGER opening_balances_start_update
BEFORE UPDATE ON opening_balances
WHEN NEW.start_date > (SELECT min(receipt_date) FROM official_receipts WHERE status <> 'replaced')
BEGIN
    SELECT RAISE(ABORT, 'a receipt is dated before the start month');
END;

CREATE TRIGGER official_receipts_not_before_start
BEFORE INSERT ON official_receipts
WHEN NEW.receipt_date < (SELECT start_date FROM opening_balances)
BEGIN
    SELECT RAISE(ABORT, 'the receipt is dated before the start month');
END;

-- ----- Protection of deposits --------------------------------------------------

CREATE TRIGGER deposits_not_before_start
BEFORE INSERT ON deposits
WHEN NEW.deposit_date < coalesce((SELECT start_date FROM opening_balances), '9999-99-99')
BEGIN
    SELECT RAISE(ABORT, 'the deposit is dated before the start month');
END;

CREATE TRIGGER deposits_no_delete
BEFORE DELETE ON deposits
BEGIN
    SELECT RAISE(ABORT, 'deposits cannot be deleted');
END;

CREATE TRIGGER deposits_final
BEFORE UPDATE ON deposits
WHEN OLD.status <> 'posted'
    OR NEW.status <> 'cancelled'
    OR NEW.id IS NOT OLD.id
    OR NEW.deposit_date IS NOT OLD.deposit_date
    OR NEW.period_id IS NOT OLD.period_id
    OR NEW.bank_account_id IS NOT OLD.bank_account_id
    OR NEW.reference IS NOT OLD.reference
    OR NEW.item_count IS NOT OLD.item_count
    OR NEW.total_centavos IS NOT OLD.total_centavos
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'deposits cannot be changed');
END;

CREATE TRIGGER deposit_items_deposited_once
BEFORE INSERT ON deposit_items
WHEN EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE d.status = 'posted' AND i.form = NEW.form
        AND i.rcd_id IS NEW.rcd_id
        AND i.opening_cash_item_id IS NEW.opening_cash_item_id
)
BEGIN
    SELECT RAISE(ABORT, 'this money is already in a posted deposit');
END;

-- An item is always the whole cash or the whole checks of a posted RCD that
-- ended by the deposit's date, or a whole opening line still in effect.
CREATE TRIGGER deposit_items_whole
BEFORE INSERT ON deposit_items
WHEN NOT EXISTS (
    SELECT 1 FROM rcds r JOIN deposits d ON d.id = NEW.deposit_id
    WHERE r.id = NEW.rcd_id AND r.status = 'posted' AND r.to_date <= d.deposit_date
        AND NEW.amount_centavos =
            CASE NEW.form WHEN 'cash' THEN r.cash_centavos ELSE r.check_centavos END
) AND NOT EXISTS (
    SELECT 1 FROM opening_cash_items o
    WHERE o.id = NEW.opening_cash_item_id AND o.replaced_at IS NULL
        AND o.form = NEW.form AND o.amount_centavos = NEW.amount_centavos
)
BEGIN
    SELECT RAISE(ABORT, 'the item does not match what was collected');
END;

-- Nothing can be added to a complete or cancelled deposit.
CREATE TRIGGER deposit_items_within_deposit
BEFORE INSERT ON deposit_items
WHEN EXISTS (
    SELECT 1 FROM deposits d
    WHERE d.id = NEW.deposit_id AND (
        d.status <> 'posted'
        OR d.item_count <= (SELECT count(*) FROM deposit_items WHERE deposit_id = d.id)
        OR d.total_centavos < NEW.amount_centavos + (
            SELECT coalesce(sum(amount_centavos), 0) FROM deposit_items WHERE deposit_id = d.id
        )
    )
)
BEGIN
    SELECT RAISE(ABORT, 'the deposit is complete');
END;

CREATE TRIGGER deposit_items_no_update BEFORE UPDATE ON deposit_items
BEGIN SELECT RAISE(ABORT, 'deposits cannot be changed'); END;
CREATE TRIGGER deposit_items_no_delete BEFORE DELETE ON deposit_items
BEGIN SELECT RAISE(ABORT, 'deposits cannot be deleted'); END;

-- ----- Protection of what was deposited ----------------------------------------

CREATE TRIGGER rcds_deposited
BEFORE UPDATE ON rcds
WHEN EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.rcd_id = OLD.id AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD is in a posted deposit');
END;
