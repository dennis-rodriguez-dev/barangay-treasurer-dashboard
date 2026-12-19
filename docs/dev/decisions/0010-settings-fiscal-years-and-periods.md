# 0010: Settings, fiscal years and periods

- **Status:** Accepted
- **Date:** 2026-12-19 (plan approved 2026-12-19, decisions D2 to D6 and interpretations I1 to I5 and I10)
- **Task:** M1-10 (PR 4)
- **Code:** `crates/core/src/settings.rs`, `crates/core/src/periods.rs`, `crates/core/src/navigation.rs` (`Page::Settings`, `Page::FiscalYears`), `crates/storage/src/{settings,profile,fiscal_years}.rs`, `crates/storage/src/commands/` (nine commands), `src/lib/components/Tabs.svelte`, `src/lib/screens/SettingsPage.svelte`, `src/lib/screens/settings/`, `src/lib/screens/FiscalYearsPage.svelte`
- **Tests:** unit tests in `settings.rs`, `periods.rs` and `navigation.rs`; `crates/storage/tests/settings_and_profile.rs`, `fiscal_years.rs`, `settings_commands.rs`, `command_table.rs`; Playwright tests in `tests/ui/settings.spec.ts`, `fiscal-years.spec.ts` and `gallery.spec.ts` (tabs)

## Context

M1-10 adds the Settings tabs (Barangay profile, Signatories, Security, Numbering, Display), the fiscal years list and 12 open periods per year. Migration 0001 already has the `barangay_profile`, `settings`, `fiscal_years` and `accounting_periods` tables, so no migration is needed. The guard needs a feature on every non-public command ([0007](0007-feature-registry-entitlements-and-command-guard.md), rule 10), but none of the 18 requirements is "Settings". The `settings` table also holds `audit.chain_head`, which only the audit service may write ([0004](0004-audit-log-hash-chain.md)).

## Decision

### Features and permissions

1. No feature is added and the role matrix is unchanged. Existing keys are reused:

   | Page or commands | Feature | Permission |
   | --- | --- | --- |
   | Settings page; Security tab (`get_security_settings`, `save_security_settings`) | `security.local_password` (platform) | `settings.manage` (Administrator) |
   | Barangay profile, Signatories, Numbering, Display (`get_settings`, `save_barangay_profile`, `save_signatories`, `save_numbering`, `save_display`) | `offline.support` (platform) | `settings.manage` |
   | Fiscal years page (`list_fiscal_years`, `create_fiscal_year`) | `funds.monitoring` (core) | `fiscal_years.manage` (Treasurer) |

   Settings use platform features so the Administrator can always reach them, whatever the license state. Fiscal years follow the license through a core feature. `license.activation` is not used for anything new.
2. Reading a page needs the same permission as changing it. Reads are not activity (like `get_session`, [0008](0008-ui-shell-menu-and-activity.md)); saves are. None is allowed before a forced password change.

### Settings

3. Editable settings are an allow-list fixed in code: `SettingKey` in `treasurer-core`, each key with its default and validator. Any other key, including `audit.chain_head`, can't be read or written through these services. A stored value that fails its validator is shown as the default.
4. Each save validates every value first, then writes in one `Database::write` transaction with its audit entries. Only changed values are written and audited: `settings.update` (entity `setting`, id = key) with the value before and after, `barangay_profile.create` with every field, and `barangay_profile.update` with the changed fields only. A save that changes nothing writes nothing. An invalid value saves nothing.
5. **Barangay profile:** the first save creates the row (id 1). Barangay name, city or municipality, province and region are required (up to 100 characters); address (up to 200) and contact (up to 100) are optional. Control characters are refused.
6. **Signatories:** two names, the Punong Barangay and the Barangay Treasurer, in the existing profile columns. They can be saved only after the profile exists.
7. **Security:** `security.auto_lock_minutes`, 1 to 60 (default 10). A new time applies from the next sign-in; open sessions keep theirs. The lockout rule (5 failed attempts, 5 minutes, [0006](0006-authentication-sessions-and-roles.md)) is shown as a fixed rule and can't be changed.
8. **Numbering (provisional):** `numbering.rcd_pattern`, `numbering.rcd_serial_digits`, `numbering.dv_pattern` and `numbering.dv_serial_digits`. A pattern uses the tokens `{YYYY}`, `{MM}` and `{SERIAL}` with letters, digits, `-` and `/`, up to 40 characters; `{YYYY}` and `{SERIAL}` are required. The serial width is 3 to 6 digits (default 4); the default pattern is `{YYYY}-{MM}-{SERIAL}`. Rust returns a preview (March 2027, serial 45). The screen says the formats are placeholders until an accountant reviews them. No number is generated in M1-10: RCD numbers come with M2 and DV numbers with M4, which will compute the next serial inside the posting transaction, restart it each fiscal year and never reuse a number. There is no claim of compliance with COA or DBM requirements.
9. **Display:** `display.text_size`, `normal` (default) or `larger`. It travels in `SessionInfo.textSize` and applies to every signed-in screen. The sign-in screens keep the normal size.

### Fiscal years and periods

10. A fiscal year runs from 1 January to 31 December. It can be created for any year from 2000 to next year, by today's date in Philippine time. A year can be created once.
11. Creating a year also creates its 12 monthly accounting periods, all open, with their dates computed in Rust (leap years included), in one transaction with one audit entry (`fiscal_years.create`, entity `fiscal_year`) that lists the year and its periods.
12. In M1, years and periods can't be edited, closed, reopened or deleted. Closing and reopening come with later milestones under the existing permissions.

## Consequences

- The setup wizard (M1-14) reuses these services.
- A new setting adds a `SettingKey` with its validator and a test. A new page adds its `Page` with feature and permission ([0008](0008-ui-shell-menu-and-activity.md)).
- M2 and M4 read the numbering settings when they generate numbers, and add the uniqueness constraints in their own migrations.
- The period model is frozen at the M1 exit gate. Changing it needs a new decision.
