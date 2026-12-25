-- Migration 0006: direct bank credits (task M3-05, decision 0017, rule 12).
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- Money the bank credits directly, such as the National Tax Allotment. It
-- never passes through cash in treasury or an RCD. A posted credit is final:
-- the triggers below make SQLite itself refuse to delete or change one,
-- except to cancel it.
--
-- No existing table changes. The cashbooks have no table: they are computed
-- from posted records.

CREATE TABLE bank_credits (
    id                  INTEGER PRIMARY KEY,
    credit_date         TEXT NOT NULL CHECK (credit_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    period_id           INTEGER NOT NULL REFERENCES accounting_periods (id),
    bank_account_id     INTEGER NOT NULL REFERENCES bank_accounts (id),
    reference           TEXT NOT NULL CHECK (length(trim(reference)) > 0),
    source              TEXT NOT NULL CHECK (length(trim(source)) > 0),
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

-- The same credit is never recorded twice. A cancelled one does not count.
CREATE UNIQUE INDEX bank_credits_once
    ON bank_credits (bank_account_id, credit_date, reference COLLATE NOCASE)
    WHERE status = 'posted';
CREATE INDEX bank_credits_date ON bank_credits (credit_date);

CREATE TABLE bank_credit_lines (
    id               INTEGER PRIMARY KEY,
    credit_id        INTEGER NOT NULL REFERENCES bank_credits (id),
    line_number      INTEGER NOT NULL CHECK (line_number BETWEEN 1 AND 10),
    account_id       INTEGER NOT NULL REFERENCES accounts (id),
    fund_id          INTEGER NOT NULL REFERENCES funds (id),
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos > 0),
    UNIQUE (credit_id, line_number)
) STRICT;

CREATE INDEX bank_credit_lines_account ON bank_credit_lines (account_id);
CREATE INDEX bank_credit_lines_fund ON bank_credit_lines (fund_id);

-- ----- Protection of bank credits ----------------------------------------------

CREATE TRIGGER bank_credits_not_before_start
BEFORE INSERT ON bank_credits
WHEN NEW.credit_date < coalesce((SELECT start_date FROM opening_balances), '9999-99-99')
BEGIN
    SELECT RAISE(ABORT, 'the bank credit is dated before the start month');
END;

CREATE TRIGGER bank_credits_no_delete
BEFORE DELETE ON bank_credits
BEGIN
    SELECT RAISE(ABORT, 'bank credits cannot be deleted');
END;

CREATE TRIGGER bank_credits_final
BEFORE UPDATE ON bank_credits
WHEN OLD.status <> 'posted'
    OR NEW.status <> 'cancelled'
    OR NEW.id IS NOT OLD.id
    OR NEW.credit_date IS NOT OLD.credit_date
    OR NEW.period_id IS NOT OLD.period_id
    OR NEW.bank_account_id IS NOT OLD.bank_account_id
    OR NEW.reference IS NOT OLD.reference
    OR NEW.source IS NOT OLD.source
    OR NEW.total_centavos IS NOT OLD.total_centavos
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'bank credits cannot be changed');
END;

-- Lines never add up to more than the credit, so nothing can be added to a
-- complete one.
CREATE TRIGGER bank_credit_lines_within_total
BEFORE INSERT ON bank_credit_lines
WHEN NEW.amount_centavos > (
    SELECT total_centavos FROM bank_credits WHERE id = NEW.credit_id
) - (
    SELECT coalesce(sum(amount_centavos), 0) FROM bank_credit_lines
    WHERE credit_id = NEW.credit_id
)
BEGIN
    SELECT RAISE(ABORT, 'the lines add up to more than the bank credit');
END;

CREATE TRIGGER bank_credit_lines_no_update
BEFORE UPDATE ON bank_credit_lines
BEGIN
    SELECT RAISE(ABORT, 'bank credits cannot be changed');
END;

CREATE TRIGGER bank_credit_lines_no_delete
BEFORE DELETE ON bank_credit_lines
BEGIN
    SELECT RAISE(ABORT, 'bank credits cannot be deleted');
END;

-- ----- What a bank credit protects ---------------------------------------------

-- A credit fixes the account's bank and number, as a deposit does.
CREATE TRIGGER bank_accounts_credited
BEFORE UPDATE ON bank_accounts
WHEN (NEW.id IS NOT OLD.id
    OR NEW.bank_name IS NOT OLD.bank_name
    OR NEW.account_number IS NOT OLD.account_number)
    AND EXISTS (SELECT 1 FROM bank_credits WHERE bank_account_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'the bank account is used');
END;

-- The start month can't move past a posted credit.
CREATE TRIGGER opening_balances_start_credits
BEFORE UPDATE ON opening_balances
WHEN NEW.start_date > (SELECT min(credit_date) FROM bank_credits WHERE status = 'posted')
BEGIN
    SELECT RAISE(ABORT, 'a bank credit is dated before the start month');
END;
