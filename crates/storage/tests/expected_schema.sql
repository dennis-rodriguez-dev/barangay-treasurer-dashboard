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

CREATE INDEX accounts_parent ON accounts (parent_id);

CREATE INDEX audit_log_entity ON audit_log (entity_type, entity_id);

CREATE INDEX audit_log_occurred ON audit_log (occurred_at);

CREATE INDEX sessions_user ON sessions (user_id);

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
