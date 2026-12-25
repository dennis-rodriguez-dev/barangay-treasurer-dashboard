-- Migration 0003: official receipts (task M2-01, decision 0015).
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- Booklets of pre-numbered official receipts, the receipts recorded from
-- them, and each receipt's lines. A stored receipt is final: the triggers
-- below make SQLite itself refuse to delete one, or to change anything but
-- its status, whoever asks. The only status changes are from posted to
-- cancelled or replaced, once.
--
-- No existing table changes.

-- A booklet of receipts with consecutive numbers. The printed number is
-- number padded with zeros to number_width, followed by the series letters.
-- Numbers from first_number to start_number - 1 were used before the app.
CREATE TABLE or_booklets (
    id                  INTEGER PRIMARY KEY,
    series              TEXT NOT NULL DEFAULT '',
    number_width        INTEGER NOT NULL CHECK (number_width BETWEEN 1 AND 9),
    first_number        INTEGER NOT NULL CHECK (first_number >= 1),
    start_number        INTEGER NOT NULL,
    last_number         INTEGER NOT NULL,
    received_on         TEXT NOT NULL CHECK (received_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    CHECK (first_number <= start_number AND start_number <= last_number)
) STRICT;

CREATE INDEX or_booklets_range ON or_booklets (series, first_number);

-- One entry per recorded receipt. A paper receipt spoiled before anything
-- was collected is a cancelled entry with no payor, payment or lines.
CREATE TABLE official_receipts (
    id                  INTEGER PRIMARY KEY,
    booklet_id          INTEGER NOT NULL REFERENCES or_booklets (id),
    receipt_number      INTEGER NOT NULL,
    receipt_date        TEXT NOT NULL CHECK (receipt_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    period_id           INTEGER NOT NULL REFERENCES accounting_periods (id),
    payor               TEXT CHECK (length(trim(payor)) > 0),
    payment_mode        TEXT CHECK (payment_mode IN ('cash', 'check')),
    check_bank          TEXT,
    check_number        TEXT,
    check_date          TEXT CHECK (check_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    total_centavos      INTEGER NOT NULL CHECK (total_centavos >= 0),
    status              TEXT NOT NULL CHECK (status IN ('posted', 'cancelled', 'replaced')),
    status_reason       TEXT CHECK (length(trim(status_reason)) > 0),
    status_at           TEXT,
    status_by_user_id   INTEGER REFERENCES users (id),
    -- The wrongly typed entry this one corrects.
    replaces_id         INTEGER UNIQUE REFERENCES official_receipts (id),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    CHECK ((payor IS NULL) = (payment_mode IS NULL)),
    CHECK ((payor IS NULL) = (total_centavos = 0)),
    CHECK (payor IS NOT NULL OR status = 'cancelled'),
    CHECK (coalesce(payment_mode = 'check', 0) = (check_bank IS NOT NULL)),
    CHECK ((check_bank IS NULL) = (check_number IS NULL)),
    CHECK ((check_bank IS NULL) = (check_date IS NULL)),
    CHECK ((status = 'posted') = (status_reason IS NULL)),
    CHECK ((status_reason IS NULL) = (status_at IS NULL)),
    CHECK ((status_reason IS NULL) = (status_by_user_id IS NULL))
) STRICT;

-- A receipt number has one entry in effect. Entries replaced by a
-- correction stay on record and do not count.
CREATE UNIQUE INDEX official_receipts_number
    ON official_receipts (booklet_id, receipt_number) WHERE status <> 'replaced';
CREATE INDEX official_receipts_date ON official_receipts (receipt_date);

CREATE TABLE official_receipt_lines (
    id               INTEGER PRIMARY KEY,
    receipt_id       INTEGER NOT NULL REFERENCES official_receipts (id),
    line_number      INTEGER NOT NULL CHECK (line_number BETWEEN 1 AND 10),
    account_id       INTEGER NOT NULL REFERENCES accounts (id),
    fund_id          INTEGER NOT NULL REFERENCES funds (id),
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos > 0),
    UNIQUE (receipt_id, line_number)
) STRICT;

CREATE INDEX official_receipt_lines_account ON official_receipt_lines (account_id);
CREATE INDEX official_receipt_lines_fund ON official_receipt_lines (fund_id);

-- ----- Protection ------------------------------------------------------------

CREATE TRIGGER or_booklets_no_delete
BEFORE DELETE ON or_booklets
BEGIN
    SELECT RAISE(ABORT, 'receipt booklets cannot be deleted');
END;

CREATE TRIGGER or_booklets_used_no_update
BEFORE UPDATE ON or_booklets
WHEN EXISTS (SELECT 1 FROM official_receipts WHERE booklet_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'a used receipt booklet cannot be changed');
END;

CREATE TRIGGER official_receipts_number_in_booklet
BEFORE INSERT ON official_receipts
WHEN NOT EXISTS (
    SELECT 1 FROM or_booklets
    WHERE id = NEW.booklet_id AND NEW.receipt_number BETWEEN start_number AND last_number
)
BEGIN
    SELECT RAISE(ABORT, 'the receipt number is not in the booklet');
END;

CREATE TRIGGER official_receipts_no_delete
BEFORE DELETE ON official_receipts
BEGIN
    SELECT RAISE(ABORT, 'official receipts cannot be deleted');
END;

CREATE TRIGGER official_receipts_final
BEFORE UPDATE ON official_receipts
WHEN OLD.status <> 'posted'
    OR NEW.status = 'posted'
    OR NEW.id IS NOT OLD.id
    OR NEW.booklet_id IS NOT OLD.booklet_id
    OR NEW.receipt_number IS NOT OLD.receipt_number
    OR NEW.receipt_date IS NOT OLD.receipt_date
    OR NEW.period_id IS NOT OLD.period_id
    OR NEW.payor IS NOT OLD.payor
    OR NEW.payment_mode IS NOT OLD.payment_mode
    OR NEW.check_bank IS NOT OLD.check_bank
    OR NEW.check_number IS NOT OLD.check_number
    OR NEW.check_date IS NOT OLD.check_date
    OR NEW.total_centavos IS NOT OLD.total_centavos
    OR NEW.replaces_id IS NOT OLD.replaces_id
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'official receipts cannot be changed');
END;

-- Lines never add up to more than the receipt's total, so nothing can be
-- added to a complete receipt.
CREATE TRIGGER official_receipt_lines_within_total
BEFORE INSERT ON official_receipt_lines
WHEN NEW.amount_centavos > (
    SELECT total_centavos FROM official_receipts WHERE id = NEW.receipt_id
) - (
    SELECT coalesce(sum(amount_centavos), 0) FROM official_receipt_lines
    WHERE receipt_id = NEW.receipt_id
)
BEGIN
    SELECT RAISE(ABORT, 'the lines add up to more than the receipt');
END;

CREATE TRIGGER official_receipt_lines_no_update
BEFORE UPDATE ON official_receipt_lines
BEGIN
    SELECT RAISE(ABORT, 'official receipts cannot be changed');
END;

CREATE TRIGGER official_receipt_lines_no_delete
BEFORE DELETE ON official_receipt_lines
BEGIN
    SELECT RAISE(ABORT, 'official receipts cannot be deleted');
END;
