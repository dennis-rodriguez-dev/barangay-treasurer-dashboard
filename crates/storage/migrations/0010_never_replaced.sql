-- Migration 0010: rows that may not be deleted may not be replaced either.
--
-- FROZEN once merged into main. Never edit this file; every schema change is
-- a new numbered migration.
--
-- When INSERT OR REPLACE or UPDATE OR REPLACE meets an existing row, SQLite
-- removes that row without firing its delete triggers. Each table below has a
-- delete trigger, and these triggers close that way around it. Vouchers and
-- checks got the same protection in migration 0009.
--
-- Each condition covers the primary key and every unique index of its table,
-- so the only inserts refused are those a unique index refuses anyway. That
-- includes ON CONFLICT DO UPDATE, which the app must not use on these tables.
--
-- Triggers only: no table, index or row changes.

-- ----- Audit log and months ----------------------------------------------------

CREATE TRIGGER audit_log_never_replaced
BEFORE INSERT ON audit_log
WHEN EXISTS (SELECT 1 FROM audit_log WHERE id = NEW.id OR hash = NEW.hash)
BEGIN
    SELECT RAISE(ABORT, 'the audit entry exists');
END;

CREATE TRIGGER accounting_periods_never_replaced
BEFORE INSERT ON accounting_periods
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE id = NEW.id OR (fiscal_year_id = NEW.fiscal_year_id AND month = NEW.month)
)
BEGIN
    SELECT RAISE(ABORT, 'the month exists');
END;

-- ----- Collections -------------------------------------------------------------

CREATE TRIGGER or_booklets_never_replaced
BEFORE INSERT ON or_booklets
WHEN EXISTS (SELECT 1 FROM or_booklets WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the booklet exists');
END;

CREATE TRIGGER official_receipts_never_replaced
BEFORE INSERT ON official_receipts
WHEN EXISTS (
    SELECT 1 FROM official_receipts
    WHERE id = NEW.id OR replaces_id = NEW.replaces_id
        OR (booklet_id = NEW.booklet_id AND receipt_number = NEW.receipt_number
            AND status <> 'replaced' AND NEW.status <> 'replaced')
)
BEGIN
    SELECT RAISE(ABORT, 'the receipt or its number exists');
END;

CREATE TRIGGER official_receipt_lines_never_replaced
BEFORE INSERT ON official_receipt_lines
WHEN EXISTS (
    SELECT 1 FROM official_receipt_lines
    WHERE id = NEW.id OR (receipt_id = NEW.receipt_id AND line_number = NEW.line_number)
)
BEGIN
    SELECT RAISE(ABORT, 'the receipt line exists');
END;

-- ----- RCDs --------------------------------------------------------------------

CREATE TRIGGER rcds_never_replaced
BEFORE INSERT ON rcds
WHEN EXISTS (
    SELECT 1 FROM rcds
    WHERE id = NEW.id OR number = NEW.number
        OR (fiscal_year_id = NEW.fiscal_year_id AND serial = NEW.serial)
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD or its number exists');
END;

CREATE TRIGGER rcd_receipts_never_replaced
BEFORE INSERT ON rcd_receipts
WHEN EXISTS (
    SELECT 1 FROM rcd_receipts
    WHERE rcd_id = NEW.rcd_id AND receipt_id = NEW.receipt_id
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD has the receipt');
END;

CREATE TRIGGER rcd_booklets_never_replaced
BEFORE INSERT ON rcd_booklets
WHEN EXISTS (
    SELECT 1 FROM rcd_booklets
    WHERE rcd_id = NEW.rcd_id AND booklet_id = NEW.booklet_id
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD has the booklet');
END;

CREATE TRIGGER rcd_totals_never_replaced
BEFORE INSERT ON rcd_totals
WHEN EXISTS (
    SELECT 1 FROM rcd_totals
    WHERE rcd_id = NEW.rcd_id AND kind = NEW.kind AND code = NEW.code
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD has the total');
END;

-- ----- Deposits and bank credits -----------------------------------------------

CREATE TRIGGER bank_accounts_never_replaced
BEFORE INSERT ON bank_accounts
WHEN EXISTS (
    SELECT 1 FROM bank_accounts
    WHERE id = NEW.id
        OR (bank_name = NEW.bank_name COLLATE NOCASE
            AND account_number = NEW.account_number COLLATE NOCASE)
)
BEGIN
    SELECT RAISE(ABORT, 'the bank account exists');
END;

CREATE TRIGGER opening_balances_never_replaced
BEFORE INSERT ON opening_balances
WHEN EXISTS (SELECT 1 FROM opening_balances WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the opening balances exist');
END;

CREATE TRIGGER opening_cash_items_never_replaced
BEFORE INSERT ON opening_cash_items
WHEN EXISTS (SELECT 1 FROM opening_cash_items WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the opening cash item exists');
END;

CREATE TRIGGER deposits_never_replaced
BEFORE INSERT ON deposits
WHEN EXISTS (SELECT 1 FROM deposits WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the deposit exists');
END;

CREATE TRIGGER deposit_items_never_replaced
BEFORE INSERT ON deposit_items
WHEN EXISTS (SELECT 1 FROM deposit_items WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the deposit item exists');
END;

CREATE TRIGGER bank_credits_never_replaced
BEFORE INSERT ON bank_credits
WHEN EXISTS (
    SELECT 1 FROM bank_credits
    WHERE id = NEW.id
        OR (status = 'posted' AND NEW.status = 'posted'
            AND bank_account_id = NEW.bank_account_id AND credit_date = NEW.credit_date
            AND reference = NEW.reference COLLATE NOCASE)
)
BEGIN
    SELECT RAISE(ABORT, 'the bank credit exists');
END;

CREATE TRIGGER bank_credit_lines_never_replaced
BEFORE INSERT ON bank_credit_lines
WHEN EXISTS (
    SELECT 1 FROM bank_credit_lines
    WHERE id = NEW.id OR (credit_id = NEW.credit_id AND line_number = NEW.line_number)
)
BEGIN
    SELECT RAISE(ABORT, 'the bank credit line exists');
END;

-- ----- Month closing -----------------------------------------------------------

CREATE TRIGGER month_closings_never_replaced
BEFORE INSERT ON month_closings
WHEN EXISTS (
    SELECT 1 FROM month_closings
    WHERE id = NEW.id
        OR (period_id = NEW.period_id AND reopened_at IS NULL AND NEW.reopened_at IS NULL)
)
BEGIN
    SELECT RAISE(ABORT, 'the month closing exists');
END;

CREATE TRIGGER month_closing_balances_never_replaced
BEFORE INSERT ON month_closing_balances
WHEN EXISTS (
    SELECT 1 FROM month_closing_balances
    WHERE id = NEW.id
        OR (closing_id = NEW.closing_id
            AND coalesce(bank_account_id, 0) = coalesce(NEW.bank_account_id, 0))
)
BEGIN
    SELECT RAISE(ABORT, 'the closing balance exists');
END;

-- ----- Budgets -----------------------------------------------------------------

CREATE TRIGGER appropriations_never_replaced
BEFORE INSERT ON appropriations
WHEN EXISTS (
    SELECT 1 FROM appropriations
    WHERE id = NEW.id
        OR (fiscal_year_id = NEW.fiscal_year_id AND fund_id = NEW.fund_id
            AND account_id = NEW.account_id)
)
BEGIN
    SELECT RAISE(ABORT, 'the budget item exists');
END;

CREATE TRIGGER budget_entries_never_replaced
BEFORE INSERT ON budget_entries
WHEN EXISTS (SELECT 1 FROM budget_entries WHERE id = NEW.id AND status <> 'draft')
BEGIN
    SELECT RAISE(ABORT, 'the budget is posted');
END;

CREATE TRIGGER budget_entry_lines_never_replaced
BEFORE INSERT ON budget_entry_lines
WHEN EXISTS (
    SELECT 1 FROM budget_entry_lines
    WHERE id = NEW.id
        AND (SELECT status FROM budget_entries WHERE id = entry_id) IS NOT 'draft'
)
BEGIN
    SELECT RAISE(ABORT, 'the budget is posted');
END;

-- ----- Disbursements -----------------------------------------------------------

CREATE TRIGGER suppliers_never_replaced
BEFORE INSERT ON suppliers
WHEN EXISTS (SELECT 1 FROM suppliers WHERE id = NEW.id OR name = NEW.name COLLATE NOCASE)
BEGIN
    SELECT RAISE(ABORT, 'the supplier exists');
END;

CREATE TRIGGER voucher_lines_never_replaced
BEFORE INSERT ON voucher_lines
WHEN EXISTS (
    SELECT 1 FROM voucher_lines
    WHERE id = NEW.id
        OR (voucher_id = NEW.voucher_id
            AND (line_number = NEW.line_number OR appropriation_id = NEW.appropriation_id))
)
BEGIN
    SELECT RAISE(ABORT, 'the voucher line exists');
END;

-- ----- UPDATE OR REPLACE -------------------------------------------------------

-- Only these tables have rows whose key columns, or status, can still change.
-- Everywhere else the update triggers already refuse such a change.

CREATE TRIGGER or_booklets_never_replaced_update
BEFORE UPDATE ON or_booklets
WHEN EXISTS (
    SELECT 1 FROM or_booklets
    WHERE id = NEW.id AND id <> OLD.id
)
BEGIN
    SELECT RAISE(ABORT, 'the booklet exists');
END;

CREATE TRIGGER bank_accounts_never_replaced_update
BEFORE UPDATE ON bank_accounts
WHEN EXISTS (
    SELECT 1 FROM bank_accounts
    WHERE id <> OLD.id AND (id = NEW.id
        OR (bank_name = NEW.bank_name COLLATE NOCASE
            AND account_number = NEW.account_number COLLATE NOCASE))
)
BEGIN
    SELECT RAISE(ABORT, 'the bank account exists');
END;

CREATE TRIGGER suppliers_never_replaced_update
BEFORE UPDATE ON suppliers
WHEN EXISTS (
    SELECT 1 FROM suppliers
    WHERE id <> OLD.id AND (id = NEW.id OR name = NEW.name COLLATE NOCASE)
)
BEGIN
    SELECT RAISE(ABORT, 'the supplier exists');
END;

CREATE TRIGGER budget_entries_never_replaced_update
BEFORE UPDATE ON budget_entries
WHEN EXISTS (
    SELECT 1 FROM budget_entries
    WHERE id <> OLD.id AND kind = 'annual' AND status = 'posted'
        AND NEW.kind = 'annual' AND NEW.status = 'posted'
        AND fiscal_year_id = NEW.fiscal_year_id
)
BEGIN
    SELECT RAISE(ABORT, 'the year has a posted annual budget');
END;

CREATE TRIGGER budget_entry_lines_never_replaced_update
BEFORE UPDATE ON budget_entry_lines
WHEN EXISTS (
    SELECT 1 FROM budget_entry_lines
    WHERE id = NEW.id AND id <> OLD.id
        AND (SELECT status FROM budget_entries WHERE id = entry_id) IS NOT 'draft'
)
BEGIN
    SELECT RAISE(ABORT, 'the budget is posted');
END;
