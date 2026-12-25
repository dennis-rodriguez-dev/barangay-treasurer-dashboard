# Decision records

Short records of decisions that later work must not change without a new record. Number them in order and never edit an accepted record's decision; write a new record that replaces it instead.

| No. | Decision | Status |
| --- | --- | --- |
| [0001](0001-money-in-whole-centavos.md) | Money is stored and calculated in whole centavos | Accepted |
| [0002](0002-database-encryption-key.md) | Database encryption (SQLCipher), key in Windows Credential Manager, and rules that protect existing records | Accepted |
| [0003](0003-migrations-and-safety-copies.md) | Forward-only schema migrations in one transaction, verified safety copy before every upgrade, append-only audit log | Accepted |
| [0004](0004-audit-log-hash-chain.md) | Audit entries written in the same transaction as each change, SHA-256 hash chain with a chain head, verification at every start, no secrets in audit entries | Accepted |
| [0005](0005-testing-workflow-and-dev-profile.md) | Windows CI, manual checks only where CI cannot test, and a disposable development profile in debug builds only | Accepted |
| [0006](0006-authentication-sessions-and-roles.md) | Argon2id passwords and Administrator recovery codes, lockout, sessions and auto-lock, read-only login while the audit chain is broken, and the role permission matrix with system administration separated from financial management | Accepted |
| [0007](0007-feature-registry-entitlements-and-command-guard.md) | The 18 requirements as a fixed feature registry (Standard edition), local switches for optional features only, Ed25519 development licenses that are never commercial, and one command guard (session, then feature, then permission) for every command | Accepted |
| [0008](0008-ui-shell-menu-and-activity.md) | The sidebar menu decided in Rust and sent with the session, the barangay name in the session, `record_activity` from real input only, the Lock, Forgot password and Change password screens, the maximized window, and UI tests with a synthetic stand-in for the commands | Accepted |
| [0009](0009-dashboard-widgets-and-refresh.md) | Dashboard widgets decided in Rust, the guarded `get_dashboard` command that is not activity, a debug-only sample widget, and refresh on open, focus and after a posting, with no timer | Accepted |
| [0010](0010-settings-fiscal-years-and-periods.md) | Settings and fiscal years reuse existing features and permissions, an allow-list of editable settings with changed-only audit entries, provisional RCD and DV number formats with no generation yet, the text size, and calendar fiscal years with 12 open periods | Accepted |
| [0011](0011-two-role-standard-product-and-mvp-scope.md) | The standard product assigns only Administrator and Treasurer (matrix unchanged), account recovery never touches financial records, essential backup only, update from a file, the simplified version 1.0 scope and the new milestone numbers | Accepted |
| [0012](0012-milestone-workflow-in-1-to-3-prs.md) | Each milestone in 1 to 3 PRs with commits by task, a 2,000-line size guide, one consolidated Windows session per milestone, and the next part's PR marks the previous part done | Accepted |
| [0013](0013-funds-and-chart-of-accounts.md) | Funds and accounts under `funds.monitoring`, never deleted, codes fixed once used (read from SQLite's foreign keys), percentages in basis points and never enforced, the fund template with its legal references, and the flat, provisional chart of accounts | Accepted |
| [0014](0014-first-run-setup.md) | First-run setup: one new public command that saves the barangay profile and creates the first Administrator in one audited transaction, refused once any Administrator exists; the Treasurer is then created through the guarded `create_user` | Accepted |
| [0015](0015-collections-and-official-receipts.md) | Collections: official receipts only, booklets that never overlap, one entry in effect per number, skipped numbers confirmed and listed, receipts never edited or deleted, cancelling and correcting with a reason, and the rules agreed for the RCD | Accepted |
| [0016](0016-rcd-posting-snapshots-and-late-receipts.md) | The RCD: every unreported receipt up to one date, what blocks posting, numbers never reused, reported receipts fixed, late receipts refused until the newest RCD is cancelled, and a stored copy that reprints never change | Accepted |
