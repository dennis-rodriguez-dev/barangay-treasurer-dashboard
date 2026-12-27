-- Migration 0009: suppliers, disbursement vouchers and checks (M6, decision
-- 0021).
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- A voucher is posted together with its check. A posted voucher is final: the
-- triggers below make SQLite itself refuse to delete or change it, except to
-- cancel it, and refuse any voucher or budget change that would leave a
-- budget item with more obligated than appropriated, on any date.
--
-- No existing table changes. New triggers protect what vouchers use.

CREATE TABLE suppliers (
    id                  INTEGER PRIMARY KEY,
    name                TEXT NOT NULL CHECK (length(trim(name)) > 0),
    address             TEXT NOT NULL,
    tin                 TEXT NOT NULL,
    contact_number      TEXT NOT NULL,
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
) STRICT;

CREATE UNIQUE INDEX suppliers_name ON suppliers (name COLLATE NOCASE);

-- One row per disbursement voucher. Its date is also the date of its check
-- and of its obligation.
CREATE TABLE vouchers (
    id                    INTEGER PRIMARY KEY,
    -- As printed. The serial restarts each fiscal year and is never reused.
    number                TEXT NOT NULL UNIQUE CHECK (length(trim(number)) > 0),
    serial                INTEGER NOT NULL CHECK (serial >= 1),
    fiscal_year_id        INTEGER NOT NULL REFERENCES fiscal_years (id),
    period_id             INTEGER NOT NULL REFERENCES accounting_periods (id),
    voucher_date          TEXT NOT NULL CHECK (voucher_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    -- NULL for a payee who is not in the directory. The payee is kept as
    -- printed, so editing a supplier never changes a voucher.
    supplier_id           INTEGER REFERENCES suppliers (id),
    payee_name            TEXT NOT NULL CHECK (length(trim(payee_name)) > 0),
    payee_address         TEXT NOT NULL,
    payee_tin             TEXT NOT NULL,
    particulars           TEXT NOT NULL CHECK (length(trim(particulars)) > 0),
    bank_account_id       INTEGER NOT NULL REFERENCES bank_accounts (id),
    line_count            INTEGER NOT NULL CHECK (line_count BETWEEN 1 AND 10),
    total_centavos        INTEGER NOT NULL CHECK (total_centavos > 0),
    -- The names on the printed voucher.
    barangay_name         TEXT NOT NULL CHECK (length(trim(barangay_name)) > 0),
    municipality          TEXT NOT NULL,
    province              TEXT NOT NULL,
    treasurer_name        TEXT NOT NULL CHECK (length(trim(treasurer_name)) > 0),
    punong_barangay_name  TEXT NOT NULL,
    status                TEXT NOT NULL CHECK (status IN ('posted', 'cancelled')),
    status_reason         TEXT CHECK (length(trim(status_reason)) > 0),
    status_at             TEXT,
    status_by_user_id     INTEGER REFERENCES users (id),
    created_by_user_id    INTEGER NOT NULL REFERENCES users (id),
    created_at            TEXT NOT NULL,
    UNIQUE (fiscal_year_id, serial),
    CHECK ((status = 'posted') = (status_reason IS NULL)),
    CHECK ((status_reason IS NULL) = (status_at IS NULL)),
    CHECK ((status_reason IS NULL) = (status_by_user_id IS NULL))
) STRICT;

CREATE INDEX vouchers_date ON vouchers (voucher_date);
CREATE INDEX vouchers_bank_account ON vouchers (bank_account_id, voucher_date);
CREATE INDEX vouchers_supplier ON vouchers (supplier_id);

-- What a voucher is charged to: each line is an obligation of one budget item.
CREATE TABLE voucher_lines (
    id                INTEGER PRIMARY KEY,
    voucher_id        INTEGER NOT NULL REFERENCES vouchers (id),
    line_number       INTEGER NOT NULL CHECK (line_number BETWEEN 1 AND 10),
    appropriation_id  INTEGER NOT NULL REFERENCES appropriations (id),
    amount_centavos   INTEGER NOT NULL CHECK (amount_centavos > 0),
    UNIQUE (voucher_id, line_number),
    UNIQUE (voucher_id, appropriation_id)
) STRICT;

CREATE INDEX voucher_lines_item ON voucher_lines (appropriation_id);

-- Every check number used. A voucher has one issued check; a spoiled one that
-- was replaced stays here as cancelled.
CREATE TABLE checks (
    id                  INTEGER PRIMARY KEY,
    voucher_id          INTEGER NOT NULL REFERENCES vouchers (id),
    bank_account_id     INTEGER NOT NULL REFERENCES bank_accounts (id),
    check_number        TEXT NOT NULL CHECK (
        length(check_number) <= 20 AND check_number NOT GLOB '*[^0-9]*'
        AND length(ltrim(check_number, '0')) > 0
    ),
    status              TEXT NOT NULL CHECK (status IN ('issued', 'cancelled')),
    status_reason       TEXT CHECK (length(trim(status_reason)) > 0),
    status_at           TEXT,
    status_by_user_id   INTEGER REFERENCES users (id),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    CHECK ((status = 'issued') = (status_reason IS NULL)),
    CHECK ((status_reason IS NULL) = (status_at IS NULL)),
    CHECK ((status_reason IS NULL) = (status_by_user_id IS NULL))
) STRICT;

-- A number is used once per bank account, cancelled ones included, however
-- many zeros it starts with.
CREATE UNIQUE INDEX checks_once ON checks (bank_account_id, ltrim(check_number, '0'));
CREATE UNIQUE INDEX checks_one_issued ON checks (voucher_id) WHERE status = 'issued';
CREATE INDEX checks_voucher ON checks (voucher_id);

-- ----- Protection of suppliers and vouchers --------------------------------------

CREATE TRIGGER suppliers_no_delete
BEFORE DELETE ON suppliers
BEGIN
    SELECT RAISE(ABORT, 'suppliers cannot be deleted');
END;

CREATE TRIGGER vouchers_period
BEFORE INSERT ON vouchers
WHEN NOT EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE id = NEW.period_id AND fiscal_year_id = NEW.fiscal_year_id
        AND NEW.voucher_date BETWEEN start_date AND end_date
)
BEGIN
    SELECT RAISE(ABORT, 'the voucher is not dated in its month');
END;

CREATE TRIGGER vouchers_not_before_start
BEFORE INSERT ON vouchers
WHEN NEW.voucher_date < coalesce((SELECT start_date FROM opening_balances), '9999-99-99')
BEGIN
    SELECT RAISE(ABORT, 'the voucher is dated before the start month');
END;

-- The unique indexes already refuse these. This also stops INSERT OR REPLACE,
-- which would overwrite a voucher without firing vouchers_no_delete.
CREATE TRIGGER vouchers_never_replaced
BEFORE INSERT ON vouchers
WHEN EXISTS (
    SELECT 1 FROM vouchers
    WHERE id = NEW.id OR number = NEW.number
        OR (fiscal_year_id = NEW.fiscal_year_id AND serial = NEW.serial)
)
BEGIN
    SELECT RAISE(ABORT, 'the voucher or its number exists');
END;

CREATE TRIGGER vouchers_no_delete
BEFORE DELETE ON vouchers
BEGIN
    SELECT RAISE(ABORT, 'vouchers cannot be deleted');
END;

CREATE TRIGGER vouchers_final
BEFORE UPDATE ON vouchers
WHEN OLD.status <> 'posted'
    OR NEW.status <> 'cancelled'
    OR NEW.id IS NOT OLD.id
    OR NEW.number IS NOT OLD.number
    OR NEW.serial IS NOT OLD.serial
    OR NEW.fiscal_year_id IS NOT OLD.fiscal_year_id
    OR NEW.period_id IS NOT OLD.period_id
    OR NEW.voucher_date IS NOT OLD.voucher_date
    OR NEW.supplier_id IS NOT OLD.supplier_id
    OR NEW.payee_name IS NOT OLD.payee_name
    OR NEW.payee_address IS NOT OLD.payee_address
    OR NEW.payee_tin IS NOT OLD.payee_tin
    OR NEW.particulars IS NOT OLD.particulars
    OR NEW.bank_account_id IS NOT OLD.bank_account_id
    OR NEW.line_count IS NOT OLD.line_count
    OR NEW.total_centavos IS NOT OLD.total_centavos
    OR NEW.barangay_name IS NOT OLD.barangay_name
    OR NEW.municipality IS NOT OLD.municipality
    OR NEW.province IS NOT OLD.province
    OR NEW.treasurer_name IS NOT OLD.treasurer_name
    OR NEW.punong_barangay_name IS NOT OLD.punong_barangay_name
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'vouchers cannot be changed');
END;

-- The check is cancelled first, so no issued check is left without a voucher.
CREATE TRIGGER vouchers_check_cancelled_first
BEFORE UPDATE ON vouchers
WHEN NEW.status = 'cancelled'
    AND EXISTS (SELECT 1 FROM checks WHERE voucher_id = OLD.id AND status = 'issued')
BEGIN
    SELECT RAISE(ABORT, 'the voucher still has an issued check');
END;

CREATE TRIGGER vouchers_closed_insert
BEFORE INSERT ON vouchers
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (NEW.voucher_date BETWEEN start_date AND end_date OR id = NEW.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER vouchers_closed_update
BEFORE UPDATE ON vouchers
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND (OLD.voucher_date BETWEEN start_date AND end_date OR id = OLD.period_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

-- ----- Protection of voucher lines -----------------------------------------------

-- Nothing can be added to a complete or cancelled voucher, and a complete one
-- adds up to its total.
CREATE TRIGGER voucher_lines_within_voucher
BEFORE INSERT ON voucher_lines
WHEN NOT EXISTS (
    SELECT 1 FROM vouchers v
    WHERE v.id = NEW.voucher_id AND v.status = 'posted'
        AND NEW.line_number <= v.line_count
        AND CASE (SELECT count(*) + 1 FROM voucher_lines WHERE voucher_id = v.id)
            WHEN v.line_count THEN NEW.amount_centavos = v.total_centavos - (
                SELECT coalesce(sum(amount_centavos), 0) FROM voucher_lines WHERE voucher_id = v.id
            )
            ELSE NEW.amount_centavos < v.total_centavos - (
                SELECT coalesce(sum(amount_centavos), 0) FROM voucher_lines WHERE voucher_id = v.id
            )
        END
)
BEGIN
    SELECT RAISE(ABORT, 'the line does not fit the voucher');
END;

-- A line is charged to an item of the voucher's own year, or to a continuing
-- item of an earlier one.
CREATE TRIGGER voucher_lines_item_year
BEFORE INSERT ON voucher_lines
WHEN NOT EXISTS (
    SELECT 1 FROM vouchers v JOIN fiscal_years vy ON vy.id = v.fiscal_year_id
    JOIN appropriations a ON a.id = NEW.appropriation_id
    JOIN fiscal_years ay ON ay.id = a.fiscal_year_id
    WHERE v.id = NEW.voucher_id
        AND (ay.year = vy.year OR (ay.year < vy.year AND a.is_continuing = 1))
)
BEGIN
    SELECT RAISE(ABORT, 'the budget item is not of this year and does not continue');
END;

-- The item's posted budget covers everything obligated, on the voucher's date
-- and on the date of every later voucher and supplemental budget.
CREATE TRIGGER voucher_lines_within_budget
AFTER INSERT ON voucher_lines
WHEN EXISTS (
    SELECT 1
    FROM appropriations a JOIN (
        SELECT v.voucher_date AS day
        FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id
        WHERE l.appropriation_id = NEW.appropriation_id AND v.status = 'posted'
        UNION
        SELECT e.ordinance_date
        FROM appropriations i
        JOIN budget_entry_lines b ON b.fund_id = i.fund_id AND b.account_id = i.account_id
        JOIN budget_entries e ON e.id = b.entry_id AND e.fiscal_year_id = i.fiscal_year_id
        WHERE i.id = NEW.appropriation_id AND e.status = 'posted' AND e.kind = 'supplemental'
            AND b.amount_centavos < 0
    ) d
    WHERE a.id = NEW.appropriation_id
        AND d.day >= (SELECT voucher_date FROM vouchers WHERE id = NEW.voucher_id)
        AND (
            SELECT coalesce(sum(b.amount_centavos), 0)
            FROM budget_entry_lines b JOIN budget_entries e ON e.id = b.entry_id
            WHERE b.fund_id = a.fund_id AND b.account_id = a.account_id
                AND e.fiscal_year_id = a.fiscal_year_id AND e.status = 'posted'
                AND (e.kind = 'annual' OR e.ordinance_date <= d.day)
        ) < (
            SELECT sum(l.amount_centavos)
            FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id
            WHERE l.appropriation_id = a.id AND v.status = 'posted' AND v.voucher_date <= d.day
        )
)
BEGIN
    SELECT RAISE(ABORT, 'more would be obligated than is appropriated');
END;

CREATE TRIGGER voucher_lines_no_update BEFORE UPDATE ON voucher_lines
BEGIN SELECT RAISE(ABORT, 'vouchers cannot be changed'); END;
CREATE TRIGGER voucher_lines_no_delete BEFORE DELETE ON voucher_lines
BEGIN SELECT RAISE(ABORT, 'vouchers cannot be deleted'); END;

-- ----- Protection of checks ------------------------------------------------------

CREATE TRIGGER checks_of_voucher
BEFORE INSERT ON checks
WHEN NEW.status <> 'issued' OR NOT EXISTS (
    SELECT 1 FROM vouchers
    WHERE id = NEW.voucher_id AND status = 'posted' AND bank_account_id = NEW.bank_account_id
)
BEGIN
    SELECT RAISE(ABORT, 'the check does not match a posted voucher');
END;

-- The unique indexes already refuse these. This also stops INSERT OR REPLACE,
-- which would remove the older check without firing checks_no_delete.
CREATE TRIGGER checks_never_replaced
BEFORE INSERT ON checks
WHEN EXISTS (
    SELECT 1 FROM checks
    WHERE id = NEW.id
        OR (voucher_id = NEW.voucher_id AND status = 'issued')
        OR (bank_account_id = NEW.bank_account_id
            AND ltrim(check_number, '0') = ltrim(NEW.check_number, '0'))
)
BEGIN
    SELECT RAISE(ABORT, 'the voucher has a check or the number is used');
END;

CREATE TRIGGER checks_no_delete
BEFORE DELETE ON checks
BEGIN
    SELECT RAISE(ABORT, 'checks cannot be deleted');
END;

CREATE TRIGGER checks_final
BEFORE UPDATE ON checks
WHEN OLD.status <> 'issued'
    OR NEW.status <> 'cancelled'
    OR NEW.id IS NOT OLD.id
    OR NEW.voucher_id IS NOT OLD.voucher_id
    OR NEW.bank_account_id IS NOT OLD.bank_account_id
    OR NEW.check_number IS NOT OLD.check_number
    OR NEW.created_by_user_id IS NOT OLD.created_by_user_id
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'checks cannot be changed');
END;

CREATE TRIGGER checks_closed_insert
BEFORE INSERT ON checks
WHEN EXISTS (
    SELECT 1 FROM vouchers v JOIN accounting_periods p ON p.id = v.period_id
    WHERE v.id = NEW.voucher_id AND p.status = 'closed'
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

CREATE TRIGGER checks_closed_update
BEFORE UPDATE ON checks
WHEN EXISTS (
    SELECT 1 FROM vouchers v JOIN accounting_periods p ON p.id = v.period_id
    WHERE v.id = OLD.voucher_id AND p.status = 'closed'
)
BEGIN
    SELECT RAISE(ABORT, 'the month is closed');
END;

-- ----- What a voucher protects ---------------------------------------------------

-- Posting any budget, or cancelling a supplemental one, leaves every item of
-- the year with at least what is obligated, on every date.
CREATE TRIGGER budget_entries_cover_obligations
AFTER UPDATE OF status ON budget_entries
WHEN NEW.status IS NOT OLD.status
    AND NOT (OLD.kind = 'annual' AND NEW.status = 'cancelled')
    AND EXISTS (
        SELECT 1
        FROM appropriations a JOIN (
            SELECT l.appropriation_id AS item, v.voucher_date AS day
            FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id
            WHERE v.status = 'posted'
            UNION
            SELECT i.id, e.ordinance_date
            FROM appropriations i
            JOIN budget_entry_lines b ON b.fund_id = i.fund_id AND b.account_id = i.account_id
            JOIN budget_entries e ON e.id = b.entry_id AND e.fiscal_year_id = i.fiscal_year_id
            WHERE i.fiscal_year_id = OLD.fiscal_year_id AND e.status = 'posted'
                AND e.kind = 'supplemental' AND b.amount_centavos < 0
                AND EXISTS (
                    SELECT 1 FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id
                    WHERE l.appropriation_id = i.id AND v.status = 'posted'
                )
        ) d ON d.item = a.id
        WHERE a.fiscal_year_id = OLD.fiscal_year_id
            AND (
                SELECT coalesce(sum(b.amount_centavos), 0)
                FROM budget_entry_lines b JOIN budget_entries e ON e.id = b.entry_id
                WHERE b.fund_id = a.fund_id AND b.account_id = a.account_id
                    AND e.fiscal_year_id = a.fiscal_year_id AND e.status = 'posted'
                    AND (e.kind = 'annual' OR e.ordinance_date <= d.day)
            ) < (
                SELECT coalesce(sum(l.amount_centavos), 0)
                FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id
                WHERE l.appropriation_id = a.id AND v.status = 'posted' AND v.voucher_date <= d.day
            )
    )
BEGIN
    SELECT RAISE(ABORT, 'more is obligated than would be appropriated');
END;

-- An annual budget that vouchers use is only cancelled to be replaced: a draft
-- of the same year already covers everything obligated. The app posts that
-- draft in the same transaction.
CREATE TRIGGER budget_entries_annual_replaced
BEFORE UPDATE OF status ON budget_entries
WHEN OLD.kind = 'annual' AND OLD.status = 'posted' AND NEW.status = 'cancelled' AND EXISTS (
    SELECT 1
    FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id
    JOIN appropriations a ON a.id = l.appropriation_id
    WHERE a.fiscal_year_id = OLD.fiscal_year_id AND v.status = 'posted'
    GROUP BY a.id
    HAVING sum(l.amount_centavos) > coalesce((
        SELECT b.amount_centavos
        FROM budget_entry_lines b JOIN budget_entries e ON e.id = b.entry_id
        WHERE e.fiscal_year_id = a.fiscal_year_id AND e.kind = 'annual' AND e.status = 'draft'
            AND b.fund_id = a.fund_id AND b.account_id = a.account_id
    ), 0)
)
BEGIN
    SELECT RAISE(ABORT, 'vouchers use the annual budget');
END;

-- An item stays continuing while a voucher of a later year uses it.
CREATE TRIGGER appropriations_continuing_used
BEFORE UPDATE ON appropriations
WHEN OLD.is_continuing = 1 AND NEW.is_continuing = 0 AND EXISTS (
    SELECT 1 FROM voucher_lines l JOIN vouchers v ON v.id = l.voucher_id
    WHERE l.appropriation_id = OLD.id AND v.status = 'posted'
        AND v.fiscal_year_id <> OLD.fiscal_year_id
)
BEGIN
    SELECT RAISE(ABORT, 'a voucher of a later year uses the budget item');
END;

-- A voucher fixes the account's bank and number, as a deposit does.
CREATE TRIGGER bank_accounts_vouchered
BEFORE UPDATE ON bank_accounts
WHEN (NEW.id IS NOT OLD.id
    OR NEW.bank_name IS NOT OLD.bank_name
    OR NEW.account_number IS NOT OLD.account_number)
    AND EXISTS (SELECT 1 FROM vouchers WHERE bank_account_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'the bank account is used');
END;

-- The start month can't move past a posted voucher.
CREATE TRIGGER opening_balances_start_vouchers
BEFORE UPDATE ON opening_balances
WHEN NEW.start_date > (SELECT min(voucher_date) FROM vouchers WHERE status = 'posted')
BEGIN
    SELECT RAISE(ABORT, 'a voucher is dated before the start month');
END;
