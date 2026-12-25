-- Migration 0004: Report of Collections and Deposits (task M2-05,
-- decision 0016).
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- A posted RCD keeps a copy of everything it shows that could change later
-- (names, titles, balances), so a reprint is always the same. It is final:
-- the triggers below make SQLite itself refuse to delete or change one,
-- except to cancel the newest.
--
-- No existing table changes. New triggers protect reported receipts and
-- booklets.

CREATE TABLE rcds (
    id                  INTEGER PRIMARY KEY,
    number              TEXT NOT NULL UNIQUE CHECK (length(number) > 0),
    -- Counts up within the fiscal year. Never reused, even once cancelled.
    serial              INTEGER NOT NULL CHECK (serial >= 1),
    fiscal_year_id      INTEGER NOT NULL REFERENCES fiscal_years (id),
    period_id           INTEGER NOT NULL REFERENCES accounting_periods (id),
    from_date           TEXT NOT NULL CHECK (from_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    to_date             TEXT NOT NULL CHECK (to_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    receipt_count       INTEGER NOT NULL CHECK (receipt_count >= 1),
    cash_centavos       INTEGER NOT NULL CHECK (cash_centavos >= 0),
    check_centavos      INTEGER NOT NULL CHECK (check_centavos >= 0),
    total_centavos      INTEGER NOT NULL,
    barangay_name       TEXT NOT NULL CHECK (length(trim(barangay_name)) > 0),
    municipality        TEXT NOT NULL,
    province            TEXT NOT NULL,
    treasurer_name      TEXT NOT NULL CHECK (length(trim(treasurer_name)) > 0),
    status              TEXT NOT NULL CHECK (status IN ('posted', 'cancelled')),
    status_reason       TEXT CHECK (length(trim(status_reason)) > 0),
    status_at           TEXT,
    status_by_user_id   INTEGER REFERENCES users (id),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    UNIQUE (fiscal_year_id, serial),
    CHECK (from_date <= to_date),
    CHECK (total_centavos = cash_centavos + check_centavos),
    CHECK ((status = 'posted') = (status_reason IS NULL)),
    CHECK ((status_reason IS NULL) = (status_at IS NULL)),
    CHECK ((status_reason IS NULL) = (status_by_user_id IS NULL))
) STRICT;

-- The receipts in each RCD. A receipt's number, date, payor and payment
-- never change, so they are read from the receipt.
CREATE TABLE rcd_receipts (
    rcd_id           INTEGER NOT NULL REFERENCES rcds (id),
    receipt_id       INTEGER NOT NULL REFERENCES official_receipts (id),
    -- What was collected, as printed.
    nature           TEXT NOT NULL,
    is_cancelled     INTEGER NOT NULL CHECK (is_cancelled IN (0, 1)),
    -- What it counts for: zero if cancelled.
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos >= 0),
    PRIMARY KEY (rcd_id, receipt_id),
    CHECK (is_cancelled = 0 OR amount_centavos = 0)
) STRICT;

CREATE INDEX rcd_receipts_receipt ON rcd_receipts (receipt_id);

-- Totals by fund and by account, with their names as printed.
CREATE TABLE rcd_totals (
    rcd_id           INTEGER NOT NULL REFERENCES rcds (id),
    kind             TEXT NOT NULL CHECK (kind IN ('fund', 'account')),
    code             TEXT NOT NULL,
    name             TEXT NOT NULL,
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos > 0),
    PRIMARY KEY (rcd_id, kind, code)
) STRICT;

-- Accountability for official receipts. The numbers from start_number to
-- last_number were on hand before the RCD, or received in it; those up to
-- issued_last were issued, and the rest are the ending balance.
CREATE TABLE rcd_booklets (
    rcd_id        INTEGER NOT NULL REFERENCES rcds (id),
    booklet_id    INTEGER NOT NULL REFERENCES or_booklets (id),
    series        TEXT NOT NULL,
    number_width  INTEGER NOT NULL,
    start_number  INTEGER NOT NULL,
    last_number   INTEGER NOT NULL,
    is_received   INTEGER NOT NULL CHECK (is_received IN (0, 1)),
    issued_last   INTEGER,
    PRIMARY KEY (rcd_id, booklet_id),
    CHECK (start_number <= last_number),
    CHECK (issued_last IS NULL OR issued_last BETWEEN start_number AND last_number)
) STRICT;

CREATE INDEX rcd_booklets_booklet ON rcd_booklets (booklet_id);

-- ----- Protection of RCDs ------------------------------------------------------

CREATE TRIGGER rcds_no_delete
BEFORE DELETE ON rcds
BEGIN
    SELECT RAISE(ABORT, 'RCDs cannot be deleted');
END;

CREATE TRIGGER rcds_final
BEFORE UPDATE ON rcds
WHEN OLD.status <> 'posted'
    OR NEW.status <> 'cancelled'
    OR NEW.id IS NOT OLD.id
    OR NEW.number IS NOT OLD.number
    OR NEW.serial IS NOT OLD.serial
    OR NEW.fiscal_year_id IS NOT OLD.fiscal_year_id
    OR NEW.period_id IS NOT OLD.period_id
    OR NEW.from_date IS NOT OLD.from_date
    OR NEW.to_date IS NOT OLD.to_date
    OR NEW.receipt_count IS NOT OLD.receipt_count
    OR NEW.cash_centavos IS NOT OLD.cash_centavos
    OR NEW.check_centavos IS NOT OLD.check_centavos
    OR NEW.total_centavos IS NOT OLD.total_centavos
    OR NEW.barangay_name IS NOT OLD.barangay_name
    OR NEW.municipality IS NOT OLD.municipality
    OR NEW.province IS NOT OLD.province
    OR NEW.treasurer_name IS NOT OLD.treasurer_name
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'RCDs cannot be changed');
END;

CREATE TRIGGER rcds_only_newest_cancelled
BEFORE UPDATE ON rcds
WHEN EXISTS (SELECT 1 FROM rcds WHERE status = 'posted' AND id > OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'only the newest RCD can be cancelled');
END;

CREATE TRIGGER rcd_receipts_reported_once
BEFORE INSERT ON rcd_receipts
WHEN EXISTS (
    SELECT 1 FROM rcd_receipts r JOIN rcds d ON d.id = r.rcd_id
    WHERE r.receipt_id = NEW.receipt_id AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'the receipt is already in a posted RCD');
END;

-- Nothing can be added to a complete RCD.
CREATE TRIGGER rcd_receipts_within_rcd
BEFORE INSERT ON rcd_receipts
WHEN EXISTS (
    SELECT 1 FROM rcds d
    WHERE d.id = NEW.rcd_id AND (
        d.receipt_count <= (SELECT count(*) FROM rcd_receipts WHERE rcd_id = d.id)
        OR d.total_centavos < NEW.amount_centavos + (
            SELECT coalesce(sum(amount_centavos), 0) FROM rcd_receipts WHERE rcd_id = d.id
        )
    )
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD is complete');
END;

CREATE TRIGGER rcd_totals_within_rcd
BEFORE INSERT ON rcd_totals
WHEN NEW.amount_centavos + (
    SELECT coalesce(sum(amount_centavos), 0) FROM rcd_totals
    WHERE rcd_id = NEW.rcd_id AND kind = NEW.kind
) > (SELECT total_centavos FROM rcds WHERE id = NEW.rcd_id)
BEGIN
    SELECT RAISE(ABORT, 'the RCD is complete');
END;

CREATE TRIGGER rcd_receipts_no_update BEFORE UPDATE ON rcd_receipts
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be changed'); END;
CREATE TRIGGER rcd_receipts_no_delete BEFORE DELETE ON rcd_receipts
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be deleted'); END;
CREATE TRIGGER rcd_totals_no_update BEFORE UPDATE ON rcd_totals
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be changed'); END;
CREATE TRIGGER rcd_totals_no_delete BEFORE DELETE ON rcd_totals
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be deleted'); END;
CREATE TRIGGER rcd_booklets_no_update BEFORE UPDATE ON rcd_booklets
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be changed'); END;
CREATE TRIGGER rcd_booklets_no_delete BEFORE DELETE ON rcd_booklets
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be deleted'); END;

-- ----- Protection of what was reported -----------------------------------------

CREATE TRIGGER official_receipts_reported
BEFORE UPDATE ON official_receipts
WHEN EXISTS (
    SELECT 1 FROM rcd_receipts r JOIN rcds d ON d.id = r.rcd_id
    WHERE r.receipt_id = OLD.id AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'the receipt is in a posted RCD');
END;

CREATE TRIGGER official_receipts_not_behind_rcd
BEFORE INSERT ON official_receipts
WHEN NEW.receipt_date < (SELECT max(to_date) FROM rcds WHERE status = 'posted')
BEGIN
    SELECT RAISE(ABORT, 'a posted RCD already covers this date');
END;

CREATE TRIGGER or_booklets_reported_no_update
BEFORE UPDATE ON or_booklets
WHEN EXISTS (
    SELECT 1 FROM rcd_booklets b JOIN rcds d ON d.id = b.rcd_id
    WHERE b.booklet_id = OLD.id AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'the booklet is in a posted RCD');
END;
