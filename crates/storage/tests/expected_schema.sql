CREATE TABLE accounting_periods (
    id              INTEGER PRIMARY KEY,
    fiscal_year_id  INTEGER NOT NULL REFERENCES fiscal_years (id),
    month           INTEGER NOT NULL CHECK (month BETWEEN 1 AND 12),
    start_date      TEXT NOT NULL CHECK (start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    end_date        TEXT NOT NULL CHECK (end_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    status          TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
    closed_at       TEXT,
    UNIQUE (fiscal_year_id, month),
    CHECK (start_date <= end_date),
    CHECK ((status = 'closed') = (closed_at IS NOT NULL))
) STRICT;

CREATE TABLE accounts (
    id              INTEGER PRIMARY KEY,
    code            TEXT NOT NULL UNIQUE CHECK (length(trim(code)) > 0),
    title           TEXT NOT NULL CHECK (length(trim(title)) > 0),
    account_class   TEXT NOT NULL
                    CHECK (account_class IN ('asset', 'liability', 'equity', 'income', 'expense')),
    normal_balance  TEXT NOT NULL CHECK (normal_balance IN ('debit', 'credit')),
    parent_id       INTEGER REFERENCES accounts (id),
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    CHECK (parent_id IS NULL OR parent_id <> id)
) STRICT;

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

CREATE TABLE audit_log (
    id           INTEGER PRIMARY KEY,
    occurred_at  TEXT NOT NULL,
    user_id      INTEGER REFERENCES users (id),
    action       TEXT NOT NULL CHECK (length(action) > 0),
    entity_type  TEXT NOT NULL,
    entity_id    TEXT,
    before_json  TEXT,
    after_json   TEXT,
    prev_hash    TEXT NOT NULL,
    hash         TEXT NOT NULL UNIQUE
) STRICT;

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

CREATE TABLE bank_credit_lines (
    id               INTEGER PRIMARY KEY,
    credit_id        INTEGER NOT NULL REFERENCES bank_credits (id),
    line_number      INTEGER NOT NULL CHECK (line_number BETWEEN 1 AND 10),
    account_id       INTEGER NOT NULL REFERENCES accounts (id),
    fund_id          INTEGER NOT NULL REFERENCES funds (id),
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos > 0),
    UNIQUE (credit_id, line_number)
) STRICT;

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

CREATE TABLE barangay_profile (
    id                    INTEGER PRIMARY KEY CHECK (id = 1),
    barangay_name         TEXT NOT NULL CHECK (length(trim(barangay_name)) > 0),
    municipality          TEXT NOT NULL,
    province              TEXT NOT NULL,
    region                TEXT NOT NULL,
    address               TEXT NOT NULL DEFAULT '',
    contact               TEXT NOT NULL DEFAULT '',
    punong_barangay_name  TEXT NOT NULL DEFAULT '',
    treasurer_name        TEXT NOT NULL DEFAULT '',
    created_at            TEXT NOT NULL,
    updated_at            TEXT NOT NULL
) STRICT;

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

CREATE TABLE deposit_items (
    id                    INTEGER PRIMARY KEY,
    deposit_id            INTEGER NOT NULL REFERENCES deposits (id),
    rcd_id                INTEGER REFERENCES rcds (id),
    opening_cash_item_id  INTEGER REFERENCES opening_cash_items (id),
    form                  TEXT NOT NULL CHECK (form IN ('cash', 'check')),
    amount_centavos       INTEGER NOT NULL CHECK (amount_centavos > 0),
    CHECK ((rcd_id IS NULL) <> (opening_cash_item_id IS NULL))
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

CREATE TABLE feature_config (
    feature_key         TEXT PRIMARY KEY CHECK (feature_key LIKE '%_._%'),
    enabled             INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    updated_at          TEXT NOT NULL,
    updated_by_user_id  INTEGER REFERENCES users (id)
) STRICT;

CREATE TABLE fiscal_years (
    id          INTEGER PRIMARY KEY,
    year        INTEGER NOT NULL UNIQUE CHECK (year BETWEEN 2000 AND 2999),
    start_date  TEXT NOT NULL CHECK (start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    end_date    TEXT NOT NULL CHECK (end_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    status      TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
    closed_at   TEXT,
    created_at  TEXT NOT NULL,
    CHECK (start_date < end_date),
    CHECK ((status = 'closed') = (closed_at IS NOT NULL))
) STRICT;

CREATE TABLE funds (
    id            INTEGER PRIMARY KEY,
    code          TEXT NOT NULL UNIQUE CHECK (length(trim(code)) > 0),
    name          TEXT NOT NULL CHECK (length(trim(name)) > 0),
    set_aside_bp  INTEGER NOT NULL DEFAULT 0 CHECK (set_aside_bp BETWEEN 0 AND 10000),
    is_active     INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    sort_order    INTEGER NOT NULL DEFAULT 0,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
) STRICT;

CREATE TABLE license (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    license_text  TEXT NOT NULL,
    edition       TEXT NOT NULL,
    licensee      TEXT NOT NULL,
    issued_at     TEXT NOT NULL,
    expires_at    TEXT,
    installed_at  TEXT NOT NULL
) STRICT;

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

CREATE TABLE official_receipt_lines (
    id               INTEGER PRIMARY KEY,
    receipt_id       INTEGER NOT NULL REFERENCES official_receipts (id),
    line_number      INTEGER NOT NULL CHECK (line_number BETWEEN 1 AND 10),
    account_id       INTEGER NOT NULL REFERENCES accounts (id),
    fund_id          INTEGER NOT NULL REFERENCES funds (id),
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos > 0),
    UNIQUE (receipt_id, line_number)
) STRICT;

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

CREATE TABLE opening_balances (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    start_date          TEXT NOT NULL CHECK (start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-01'),
    created_by_user_id  INTEGER NOT NULL REFERENCES users (id),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
) STRICT;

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

CREATE TABLE rcd_totals (
    rcd_id           INTEGER NOT NULL REFERENCES rcds (id),
    kind             TEXT NOT NULL CHECK (kind IN ('fund', 'account')),
    code             TEXT NOT NULL,
    name             TEXT NOT NULL,
    amount_centavos  INTEGER NOT NULL CHECK (amount_centavos > 0),
    PRIMARY KEY (rcd_id, kind, code)
) STRICT;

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

CREATE TABLE role_permissions (
    role_id         INTEGER NOT NULL REFERENCES roles (id),
    permission_key  TEXT NOT NULL CHECK (permission_key LIKE '%_._%'),
    PRIMARY KEY (role_id, permission_key)
) STRICT, WITHOUT ROWID;

CREATE TABLE roles (
    id    INTEGER PRIMARY KEY,
    key   TEXT NOT NULL UNIQUE CHECK (key IN ('administrator', 'treasurer', 'encoder', 'viewer')),
    name  TEXT NOT NULL
) STRICT;

CREATE TABLE schema_version (
    version      INTEGER PRIMARY KEY CHECK (version >= 1),
    name         TEXT NOT NULL,
    checksum     TEXT NOT NULL,
    applied_at   TEXT NOT NULL,
    app_version  TEXT NOT NULL
) STRICT;

CREATE TABLE sessions (
    id                TEXT PRIMARY KEY,
    user_id           INTEGER NOT NULL REFERENCES users (id),
    started_at        TEXT NOT NULL,
    last_activity_at  TEXT NOT NULL,
    ended_at          TEXT,
    end_reason        TEXT CHECK (end_reason IN ('logout', 'timeout', 'locked', 'replaced')),
    CHECK ((ended_at IS NULL) = (end_reason IS NULL))
) STRICT;

CREATE TABLE settings (
    key                 TEXT PRIMARY KEY CHECK (length(key) > 0),
    value               TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    updated_by_user_id  INTEGER REFERENCES users (id)
) STRICT;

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

CREATE TABLE users (
    id                    INTEGER PRIMARY KEY,
    username              TEXT NOT NULL UNIQUE COLLATE NOCASE
                          CHECK (length(trim(username)) > 0),
    full_name             TEXT NOT NULL,
    role_id               INTEGER NOT NULL REFERENCES roles (id),
    password_hash         TEXT NOT NULL,
    recovery_code_hash    TEXT,
    is_active             INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    failed_attempts       INTEGER NOT NULL DEFAULT 0 CHECK (failed_attempts >= 0),
    locked_until          TEXT,
    must_change_password  INTEGER NOT NULL DEFAULT 0 CHECK (must_change_password IN (0, 1)),
    last_login_at         TEXT,
    created_at            TEXT NOT NULL,
    updated_at            TEXT NOT NULL
) STRICT;

CREATE TABLE voucher_lines (
    id                INTEGER PRIMARY KEY,
    voucher_id        INTEGER NOT NULL REFERENCES vouchers (id),
    line_number       INTEGER NOT NULL CHECK (line_number BETWEEN 1 AND 10),
    appropriation_id  INTEGER NOT NULL REFERENCES appropriations (id),
    amount_centavos   INTEGER NOT NULL CHECK (amount_centavos > 0),
    UNIQUE (voucher_id, line_number),
    UNIQUE (voucher_id, appropriation_id)
) STRICT;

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

CREATE INDEX accounts_parent ON accounts (parent_id);

CREATE INDEX appropriations_account ON appropriations (account_id);

CREATE INDEX appropriations_fund ON appropriations (fund_id);

CREATE INDEX audit_log_entity ON audit_log (entity_type, entity_id);

CREATE INDEX audit_log_occurred ON audit_log (occurred_at);

CREATE UNIQUE INDEX bank_accounts_number
    ON bank_accounts (bank_name COLLATE NOCASE, account_number COLLATE NOCASE);

CREATE INDEX bank_credit_lines_account ON bank_credit_lines (account_id);

CREATE INDEX bank_credit_lines_fund ON bank_credit_lines (fund_id);

CREATE INDEX bank_credits_date ON bank_credits (credit_date);

CREATE UNIQUE INDEX bank_credits_once
    ON bank_credits (bank_account_id, credit_date, reference COLLATE NOCASE)
    WHERE status = 'posted';

CREATE UNIQUE INDEX budget_entries_one_annual ON budget_entries (fiscal_year_id)
    WHERE kind = 'annual' AND status = 'posted';

CREATE UNIQUE INDEX budget_entries_one_draft ON budget_entries (fiscal_year_id, kind)
    WHERE status = 'draft';

CREATE INDEX budget_entry_lines_fund ON budget_entry_lines (fund_id);

CREATE INDEX budget_entry_lines_item ON budget_entry_lines (account_id, fund_id);

CREATE UNIQUE INDEX checks_once ON checks (bank_account_id, ltrim(check_number, '0'));

CREATE UNIQUE INDEX checks_one_issued ON checks (voucher_id) WHERE status = 'issued';

CREATE INDEX checks_voucher ON checks (voucher_id);

CREATE INDEX deposit_items_deposit ON deposit_items (deposit_id);

CREATE INDEX deposit_items_opening ON deposit_items (opening_cash_item_id);

CREATE INDEX deposit_items_rcd ON deposit_items (rcd_id);

CREATE INDEX deposits_bank_account ON deposits (bank_account_id);

CREATE INDEX deposits_date ON deposits (deposit_date);

CREATE UNIQUE INDEX month_closing_balances_once
    ON month_closing_balances (closing_id, coalesce(bank_account_id, 0));

CREATE UNIQUE INDEX month_closings_in_effect ON month_closings (period_id)
    WHERE reopened_at IS NULL;

CREATE INDEX official_receipt_lines_account ON official_receipt_lines (account_id);

CREATE INDEX official_receipt_lines_fund ON official_receipt_lines (fund_id);

CREATE INDEX official_receipts_date ON official_receipts (receipt_date);

CREATE UNIQUE INDEX official_receipts_number
    ON official_receipts (booklet_id, receipt_number) WHERE status <> 'replaced';

CREATE INDEX or_booklets_range ON or_booklets (series, first_number);

CREATE INDEX rcd_booklets_booklet ON rcd_booklets (booklet_id);

CREATE INDEX rcd_receipts_receipt ON rcd_receipts (receipt_id);

CREATE INDEX sessions_user ON sessions (user_id);

CREATE UNIQUE INDEX suppliers_name ON suppliers (name COLLATE NOCASE);

CREATE INDEX voucher_lines_item ON voucher_lines (appropriation_id);

CREATE INDEX vouchers_bank_account ON vouchers (bank_account_id, voucher_date);

CREATE INDEX vouchers_date ON vouchers (voucher_date);

CREATE INDEX vouchers_supplier ON vouchers (supplier_id);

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

CREATE TRIGGER accounting_periods_never_replaced
BEFORE INSERT ON accounting_periods
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE id = NEW.id OR (fiscal_year_id = NEW.fiscal_year_id AND month = NEW.month)
)
BEGIN
    SELECT RAISE(ABORT, 'the month exists');
END;

CREATE TRIGGER accounting_periods_no_delete
BEFORE DELETE ON accounting_periods
BEGIN
    SELECT RAISE(ABORT, 'accounting periods cannot be deleted');
END;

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

CREATE TRIGGER appropriations_no_delete
BEFORE DELETE ON appropriations
BEGIN
    SELECT RAISE(ABORT, 'budget items cannot be deleted');
END;

CREATE TRIGGER audit_log_never_replaced
BEFORE INSERT ON audit_log
WHEN EXISTS (SELECT 1 FROM audit_log WHERE id = NEW.id OR hash = NEW.hash)
BEGIN
    SELECT RAISE(ABORT, 'the audit entry exists');
END;

CREATE TRIGGER audit_log_no_delete
BEFORE DELETE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log entries cannot be deleted');
END;

CREATE TRIGGER audit_log_no_update
BEFORE UPDATE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log entries cannot be changed');
END;

CREATE TRIGGER bank_accounts_credited
BEFORE UPDATE ON bank_accounts
WHEN (NEW.id IS NOT OLD.id
    OR NEW.bank_name IS NOT OLD.bank_name
    OR NEW.account_number IS NOT OLD.account_number)
    AND EXISTS (SELECT 1 FROM bank_credits WHERE bank_account_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'the bank account is used');
END;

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

CREATE TRIGGER bank_accounts_no_delete
BEFORE DELETE ON bank_accounts
BEGIN
    SELECT RAISE(ABORT, 'bank accounts cannot be deleted');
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

CREATE TRIGGER bank_accounts_vouchered
BEFORE UPDATE ON bank_accounts
WHEN (NEW.id IS NOT OLD.id
    OR NEW.bank_name IS NOT OLD.bank_name
    OR NEW.account_number IS NOT OLD.account_number)
    AND EXISTS (SELECT 1 FROM vouchers WHERE bank_account_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'the bank account is used');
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

CREATE TRIGGER bank_credit_lines_no_delete
BEFORE DELETE ON bank_credit_lines
BEGIN
    SELECT RAISE(ABORT, 'bank credits cannot be deleted');
END;

CREATE TRIGGER bank_credit_lines_no_update
BEFORE UPDATE ON bank_credit_lines
BEGIN
    SELECT RAISE(ABORT, 'bank credits cannot be changed');
END;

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

CREATE TRIGGER bank_credits_no_delete
BEFORE DELETE ON bank_credits
BEGIN
    SELECT RAISE(ABORT, 'bank credits cannot be deleted');
END;

CREATE TRIGGER bank_credits_not_before_start
BEFORE INSERT ON bank_credits
WHEN NEW.credit_date < coalesce((SELECT start_date FROM opening_balances), '9999-99-99')
BEGIN
    SELECT RAISE(ABORT, 'the bank credit is dated before the start month');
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

CREATE TRIGGER budget_entries_never_replaced
BEFORE INSERT ON budget_entries
WHEN EXISTS (SELECT 1 FROM budget_entries WHERE id = NEW.id AND status <> 'draft')
BEGIN
    SELECT RAISE(ABORT, 'the budget is posted');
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

CREATE TRIGGER budget_entries_no_delete
BEFORE DELETE ON budget_entries
WHEN OLD.status <> 'draft'
BEGIN
    SELECT RAISE(ABORT, 'budgets cannot be deleted');
END;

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

CREATE TRIGGER budget_entries_start_as_draft
BEFORE INSERT ON budget_entries
WHEN NEW.status <> 'draft'
BEGIN
    SELECT RAISE(ABORT, 'a budget starts as a draft');
END;

CREATE TRIGGER budget_entry_lines_draft_delete
BEFORE DELETE ON budget_entry_lines
WHEN (SELECT status FROM budget_entries WHERE id = OLD.entry_id) IS NOT 'draft'
BEGIN
    SELECT RAISE(ABORT, 'budgets cannot be changed');
END;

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

CREATE TRIGGER checks_of_voucher
BEFORE INSERT ON checks
WHEN NEW.status <> 'issued' OR NOT EXISTS (
    SELECT 1 FROM vouchers
    WHERE id = NEW.voucher_id AND status = 'posted' AND bank_account_id = NEW.bank_account_id
)
BEGIN
    SELECT RAISE(ABORT, 'the check does not match a posted voucher');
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

CREATE TRIGGER deposit_items_never_replaced
BEFORE INSERT ON deposit_items
WHEN EXISTS (SELECT 1 FROM deposit_items WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the deposit item exists');
END;

CREATE TRIGGER deposit_items_no_delete BEFORE DELETE ON deposit_items
BEGIN SELECT RAISE(ABORT, 'deposits cannot be deleted'); END;

CREATE TRIGGER deposit_items_no_update BEFORE UPDATE ON deposit_items
BEGIN SELECT RAISE(ABORT, 'deposits cannot be changed'); END;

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

CREATE TRIGGER deposits_never_replaced
BEFORE INSERT ON deposits
WHEN EXISTS (SELECT 1 FROM deposits WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the deposit exists');
END;

CREATE TRIGGER deposits_no_delete
BEFORE DELETE ON deposits
BEGIN
    SELECT RAISE(ABORT, 'deposits cannot be deleted');
END;

CREATE TRIGGER deposits_not_before_start
BEFORE INSERT ON deposits
WHEN NEW.deposit_date < coalesce((SELECT start_date FROM opening_balances), '9999-99-99')
BEGIN
    SELECT RAISE(ABORT, 'the deposit is dated before the start month');
END;

CREATE TRIGGER month_closing_balances_before_close
BEFORE INSERT ON month_closing_balances
WHEN NOT EXISTS (
    SELECT 1 FROM month_closings c JOIN accounting_periods p ON p.id = c.period_id
    WHERE c.id = NEW.closing_id AND c.reopened_at IS NULL AND p.status = 'open'
)
BEGIN
    SELECT RAISE(ABORT, 'the month closing is complete');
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

CREATE TRIGGER month_closing_balances_no_delete BEFORE DELETE ON month_closing_balances
BEGIN SELECT RAISE(ABORT, 'month closings cannot be deleted'); END;

CREATE TRIGGER month_closing_balances_no_update BEFORE UPDATE ON month_closing_balances
BEGIN SELECT RAISE(ABORT, 'month closings cannot be changed'); END;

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

CREATE TRIGGER month_closings_no_delete
BEFORE DELETE ON month_closings
BEGIN
    SELECT RAISE(ABORT, 'month closings cannot be deleted');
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

CREATE TRIGGER official_receipt_lines_no_delete
BEFORE DELETE ON official_receipt_lines
BEGIN
    SELECT RAISE(ABORT, 'official receipts cannot be deleted');
END;

CREATE TRIGGER official_receipt_lines_no_update
BEFORE UPDATE ON official_receipt_lines
BEGIN
    SELECT RAISE(ABORT, 'official receipts cannot be changed');
END;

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

CREATE TRIGGER official_receipts_no_delete
BEFORE DELETE ON official_receipts
BEGIN
    SELECT RAISE(ABORT, 'official receipts cannot be deleted');
END;

CREATE TRIGGER official_receipts_not_before_start
BEFORE INSERT ON official_receipts
WHEN NEW.receipt_date < (SELECT start_date FROM opening_balances)
BEGIN
    SELECT RAISE(ABORT, 'the receipt is dated before the start month');
END;

CREATE TRIGGER official_receipts_not_behind_rcd
BEFORE INSERT ON official_receipts
WHEN NEW.receipt_date < (SELECT max(to_date) FROM rcds WHERE status = 'posted')
BEGIN
    SELECT RAISE(ABORT, 'a posted RCD already covers this date');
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

CREATE TRIGGER official_receipts_reported
BEFORE UPDATE ON official_receipts
WHEN EXISTS (
    SELECT 1 FROM rcd_receipts r JOIN rcds d ON d.id = r.rcd_id
    WHERE r.receipt_id = OLD.id AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'the receipt is in a posted RCD');
END;

CREATE TRIGGER opening_balances_closed
BEFORE UPDATE ON opening_balances
WHEN EXISTS (
    SELECT 1 FROM accounting_periods
    WHERE status = 'closed' AND ((SELECT start_date FROM opening_balances) BETWEEN start_date AND end_date)
)
BEGIN
    SELECT RAISE(ABORT, 'the start month is closed');
END;

CREATE TRIGGER opening_balances_locked
BEFORE UPDATE ON opening_balances
WHEN EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.opening_cash_item_id IS NOT NULL AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'a posted deposit uses the opening balances');
END;

CREATE TRIGGER opening_balances_never_replaced
BEFORE INSERT ON opening_balances
WHEN EXISTS (SELECT 1 FROM opening_balances WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the opening balances exist');
END;

CREATE TRIGGER opening_balances_no_delete
BEFORE DELETE ON opening_balances
BEGIN
    SELECT RAISE(ABORT, 'opening balances cannot be deleted');
END;

CREATE TRIGGER opening_balances_start_credits
BEFORE UPDATE ON opening_balances
WHEN NEW.start_date > (SELECT min(credit_date) FROM bank_credits WHERE status = 'posted')
BEGIN
    SELECT RAISE(ABORT, 'a bank credit is dated before the start month');
END;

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

CREATE TRIGGER opening_balances_start_vouchers
BEFORE UPDATE ON opening_balances
WHEN NEW.start_date > (SELECT min(voucher_date) FROM vouchers WHERE status = 'posted')
BEGIN
    SELECT RAISE(ABORT, 'a voucher is dated before the start month');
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

CREATE TRIGGER opening_cash_items_never_replaced
BEFORE INSERT ON opening_cash_items
WHEN EXISTS (SELECT 1 FROM opening_cash_items WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the opening cash item exists');
END;

CREATE TRIGGER opening_cash_items_no_delete
BEFORE DELETE ON opening_cash_items
BEGIN
    SELECT RAISE(ABORT, 'opening balances cannot be deleted');
END;

CREATE TRIGGER or_booklets_never_replaced
BEFORE INSERT ON or_booklets
WHEN EXISTS (SELECT 1 FROM or_booklets WHERE id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'the booklet exists');
END;

CREATE TRIGGER or_booklets_never_replaced_update
BEFORE UPDATE ON or_booklets
WHEN EXISTS (
    SELECT 1 FROM or_booklets
    WHERE id = NEW.id AND id <> OLD.id
)
BEGIN
    SELECT RAISE(ABORT, 'the booklet exists');
END;

CREATE TRIGGER or_booklets_no_delete
BEFORE DELETE ON or_booklets
BEGIN
    SELECT RAISE(ABORT, 'receipt booklets cannot be deleted');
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

CREATE TRIGGER or_booklets_used_no_update
BEFORE UPDATE ON or_booklets
WHEN EXISTS (SELECT 1 FROM official_receipts WHERE booklet_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'a used receipt booklet cannot be changed');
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

CREATE TRIGGER rcd_booklets_no_delete BEFORE DELETE ON rcd_booklets
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be deleted'); END;

CREATE TRIGGER rcd_booklets_no_update BEFORE UPDATE ON rcd_booklets
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be changed'); END;

CREATE TRIGGER rcd_receipts_never_replaced
BEFORE INSERT ON rcd_receipts
WHEN EXISTS (
    SELECT 1 FROM rcd_receipts
    WHERE rcd_id = NEW.rcd_id AND receipt_id = NEW.receipt_id
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD has the receipt');
END;

CREATE TRIGGER rcd_receipts_no_delete BEFORE DELETE ON rcd_receipts
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be deleted'); END;

CREATE TRIGGER rcd_receipts_no_update BEFORE UPDATE ON rcd_receipts
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be changed'); END;

CREATE TRIGGER rcd_receipts_reported_once
BEFORE INSERT ON rcd_receipts
WHEN EXISTS (
    SELECT 1 FROM rcd_receipts r JOIN rcds d ON d.id = r.rcd_id
    WHERE r.receipt_id = NEW.receipt_id AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'the receipt is already in a posted RCD');
END;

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

CREATE TRIGGER rcd_totals_never_replaced
BEFORE INSERT ON rcd_totals
WHEN EXISTS (
    SELECT 1 FROM rcd_totals
    WHERE rcd_id = NEW.rcd_id AND kind = NEW.kind AND code = NEW.code
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD has the total');
END;

CREATE TRIGGER rcd_totals_no_delete BEFORE DELETE ON rcd_totals
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be deleted'); END;

CREATE TRIGGER rcd_totals_no_update BEFORE UPDATE ON rcd_totals
BEGIN SELECT RAISE(ABORT, 'RCDs cannot be changed'); END;

CREATE TRIGGER rcd_totals_within_rcd
BEFORE INSERT ON rcd_totals
WHEN NEW.amount_centavos + (
    SELECT coalesce(sum(amount_centavos), 0) FROM rcd_totals
    WHERE rcd_id = NEW.rcd_id AND kind = NEW.kind
) > (SELECT total_centavos FROM rcds WHERE id = NEW.rcd_id)
BEGIN
    SELECT RAISE(ABORT, 'the RCD is complete');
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

CREATE TRIGGER rcds_deposited
BEFORE UPDATE ON rcds
WHEN EXISTS (
    SELECT 1 FROM deposit_items i JOIN deposits d ON d.id = i.deposit_id
    WHERE i.rcd_id = OLD.id AND d.status = 'posted'
)
BEGIN
    SELECT RAISE(ABORT, 'the RCD is in a posted deposit');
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

CREATE TRIGGER rcds_no_delete
BEFORE DELETE ON rcds
BEGIN
    SELECT RAISE(ABORT, 'RCDs cannot be deleted');
END;

CREATE TRIGGER rcds_only_newest_cancelled
BEFORE UPDATE ON rcds
WHEN EXISTS (SELECT 1 FROM rcds WHERE status = 'posted' AND id > OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'only the newest RCD can be cancelled');
END;

CREATE TRIGGER suppliers_never_replaced
BEFORE INSERT ON suppliers
WHEN EXISTS (SELECT 1 FROM suppliers WHERE id = NEW.id OR name = NEW.name COLLATE NOCASE)
BEGIN
    SELECT RAISE(ABORT, 'the supplier exists');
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

CREATE TRIGGER suppliers_no_delete
BEFORE DELETE ON suppliers
BEGIN
    SELECT RAISE(ABORT, 'suppliers cannot be deleted');
END;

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

CREATE TRIGGER voucher_lines_no_delete BEFORE DELETE ON voucher_lines
BEGIN SELECT RAISE(ABORT, 'vouchers cannot be deleted'); END;

CREATE TRIGGER voucher_lines_no_update BEFORE UPDATE ON voucher_lines
BEGIN SELECT RAISE(ABORT, 'vouchers cannot be changed'); END;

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

CREATE TRIGGER vouchers_not_before_start
BEFORE INSERT ON vouchers
WHEN NEW.voucher_date < coalesce((SELECT start_date FROM opening_balances), '9999-99-99')
BEGIN
    SELECT RAISE(ABORT, 'the voucher is dated before the start month');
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
