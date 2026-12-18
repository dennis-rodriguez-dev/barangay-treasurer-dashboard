-- Migration 0002: the role permission matrix (tasks M1-05 + M1-06).
--
-- FROZEN once merged into main. Never edit this file; change the matrix with
-- a new numbered migration and a matching change to
-- treasurer_core::permissions.
--
-- Fills role_permissions with a copy of the matrix compiled into the app
-- (crates/core/src/permissions.rs, decision 0006). The compiled matrix is the
-- only one used to decide what a role may do; this copy is for display (the
-- read-only role matrix screen) and is compared with the compiled matrix at
-- every start, so an edit made outside the app is noticed and grants nothing.
--
-- The Administrator handles system administration only, plus reopening a
-- closed month. The Treasurer manages funds, the chart of accounts, fiscal
-- years and periods, every financial operation, and holds every Encoder
-- permission. No schema change: rows only.

WITH matrix (role_key, permission_key) AS (VALUES
    ('administrator', 'dashboard.view'),
    ('administrator', 'reports.view'),
    ('administrator', 'periods.reopen'),
    ('administrator', 'exports.excel'),
    ('administrator', 'users.manage'),
    ('administrator', 'settings.manage'),
    ('administrator', 'license.manage'),
    ('administrator', 'backup.restore'),
    ('administrator', 'backup.create'),
    ('administrator', 'audit.view'),
    ('treasurer', 'dashboard.view'),
    ('treasurer', 'reports.view'),
    ('treasurer', 'collections.post'),
    ('treasurer', 'deposits.post'),
    ('treasurer', 'disbursements.post'),
    ('treasurer', 'checks.post'),
    ('treasurer', 'transactions.cancel'),
    ('treasurer', 'transactions.reverse'),
    ('treasurer', 'bank.reconcile'),
    ('treasurer', 'budget.manage'),
    ('treasurer', 'inventory.manage'),
    ('treasurer', 'property.manage'),
    ('treasurer', 'suppliers.manage'),
    ('treasurer', 'funds.manage'),
    ('treasurer', 'accounts.manage'),
    ('treasurer', 'fiscal_years.manage'),
    ('treasurer', 'periods.close'),
    ('treasurer', 'exports.excel'),
    ('treasurer', 'backup.create'),
    ('treasurer', 'audit.view'),
    ('encoder', 'dashboard.view'),
    ('encoder', 'reports.view'),
    ('encoder', 'collections.post'),
    ('encoder', 'deposits.post'),
    ('encoder', 'disbursements.post'),
    ('encoder', 'checks.post'),
    ('encoder', 'inventory.manage'),
    ('encoder', 'property.manage'),
    ('encoder', 'suppliers.manage'),
    ('encoder', 'exports.excel'),
    ('encoder', 'backup.create'),
    ('viewer', 'dashboard.view'),
    ('viewer', 'reports.view'),
    ('viewer', 'exports.excel')
)
INSERT INTO role_permissions (role_id, permission_key)
SELECT roles.id, matrix.permission_key
FROM matrix
JOIN roles ON roles.key = matrix.role_key;
