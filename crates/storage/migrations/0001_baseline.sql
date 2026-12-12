-- Migration 0001: baseline schema for Milestone 1 (task M1-03).
--
-- FROZEN once merged into main. Never edit this file: the app records a
-- checksum of it in every database and refuses to work with a database whose
-- recorded checksum differs. Every schema change is a new numbered migration.
--
-- Conventions (docs/dev/standards.md, docs/dev/database-schema.md):
--   * STRICT tables, so SQLite rejects a value of the wrong type.
--   * Dates are TEXT 'YYYY-MM-DD'; timestamps are TEXT UTC 'YYYY-MM-DDTHH:MM:SSZ'.
--   * Percentages are INTEGER basis points (2000 = 20%).
--   * Money columns end in _centavos (none in M1).
--   * Yes/no columns are INTEGER 0 or 1.
--
-- The migration runner executes this whole file inside one transaction,
-- together with its schema_version row.

-- ----- Barangay profile and settings ---------------------------------------

-- One row only (id = 1). Filled by the setup wizard (M1-14) and edited in
-- Settings (M1-10). Signatories are kept here.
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

-- ----- Roles and users ------------------------------------------------------

-- The four fixed roles. Seeded below; the permission matrix is added in M1-06.
CREATE TABLE roles (
    id    INTEGER PRIMARY KEY,
    key   TEXT NOT NULL UNIQUE CHECK (key IN ('administrator', 'treasurer', 'encoder', 'viewer')),
    name  TEXT NOT NULL
) STRICT;

CREATE TABLE role_permissions (
    role_id         INTEGER NOT NULL REFERENCES roles (id),
    permission_key  TEXT NOT NULL CHECK (permission_key LIKE '%_._%'),
    PRIMARY KEY (role_id, permission_key)
) STRICT, WITHOUT ROWID;

-- Password and recovery-code hashing is added in M1-05 (Argon2id). Only
-- hashes are stored, never passwords or recovery codes.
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

-- The id is a hash of the session token; the token itself is never stored.
CREATE TABLE sessions (
    id                TEXT PRIMARY KEY,
    user_id           INTEGER NOT NULL REFERENCES users (id),
    started_at        TEXT NOT NULL,
    last_activity_at  TEXT NOT NULL,
    ended_at          TEXT,
    end_reason        TEXT CHECK (end_reason IN ('logout', 'timeout', 'locked', 'replaced')),
    CHECK ((ended_at IS NULL) = (end_reason IS NULL))
) STRICT;

CREATE INDEX sessions_user ON sessions (user_id);

-- Settings that are not part of the barangay profile (security, numbering,
-- display). Values are text; the service layer parses and validates them.
CREATE TABLE settings (
    key                 TEXT PRIMARY KEY CHECK (length(key) > 0),
    value               TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    updated_by_user_id  INTEGER REFERENCES users (id)
) STRICT;

-- ----- Fiscal years and accounting periods ---------------------------------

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

-- ----- Funds and chart of accounts ------------------------------------------

-- Funds are deactivated, never deleted (rule enforced by the service in M1-11).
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

CREATE INDEX accounts_parent ON accounts (parent_id);

-- ----- Features and license -------------------------------------------------

-- Local on/off switches for optional features (M1-07). Entitlements come
-- from the license; this table cannot grant a feature the license lacks.
CREATE TABLE feature_config (
    feature_key         TEXT PRIMARY KEY CHECK (feature_key LIKE '%_._%'),
    enabled             INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    updated_at          TEXT NOT NULL,
    updated_by_user_id  INTEGER REFERENCES users (id)
) STRICT;

-- One row only (id = 1). Verified against a signing key in M1-07.
CREATE TABLE license (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    license_text  TEXT NOT NULL,
    edition       TEXT NOT NULL,
    licensee      TEXT NOT NULL,
    issued_at     TEXT NOT NULL,
    expires_at    TEXT,
    installed_at  TEXT NOT NULL
) STRICT;

-- ----- Audit log --------------------------------------------------------------

-- Append-only. The hash chain (prev_hash, hash) is written and verified by
-- the audit service in M1-04. The triggers below make SQLite itself refuse
-- to change or remove an entry, whoever asks. Only a reviewed, numbered
-- migration may change this table's structure, and the migration runner
-- refuses any migration that leaves these triggers missing.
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

CREATE INDEX audit_log_entity ON audit_log (entity_type, entity_id);
CREATE INDEX audit_log_occurred ON audit_log (occurred_at);

CREATE TRIGGER audit_log_no_update
BEFORE UPDATE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log entries cannot be changed');
END;

CREATE TRIGGER audit_log_no_delete
BEFORE DELETE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log entries cannot be deleted');
END;

-- ----- Seed data ---------------------------------------------------------------

INSERT INTO roles (id, key, name) VALUES
    (1, 'administrator', 'Administrator'),
    (2, 'treasurer', 'Treasurer'),
    (3, 'encoder', 'Encoder'),
    (4, 'viewer', 'Viewer');
