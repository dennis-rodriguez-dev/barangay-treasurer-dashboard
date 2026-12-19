# 0009: Dashboard widgets and refresh

- **Status:** Accepted
- **Date:** 2026-12-19 (plan approved 2026-12-19, decisions D1 to D5)
- **Task:** M1-15 (PR 3c)
- **Code:** `crates/core/src/dashboard.rs`, `crates/core/src/dates.rs` (`format_long_date`), `crates/storage/src/commands/` (`get_dashboard`, `DashboardInfo`), `src/lib/dashboard/`, `src/lib/screens/DashboardPage.svelte`
- **Tests:** unit tests in `dashboard.rs` and `dates.rs`; `crates/storage/tests/command_guard.rs` (`get_dashboard`), `command_table.rs`; Playwright tests in `tests/ui/dashboard.spec.ts`

## Context

M1-15 builds the dashboard shell: a widget host and registry, a welcome card, and a refresh hook for later postings, with no data yet. Decision 0008 says the UI never decides who sees a page, but says nothing about the widgets on a page, how the dashboard gets fresh values after a posting, or whether reading the dashboard keeps a session open.

## Decision

### Registry

1. Every dashboard widget is a `Widget` in `treasurer-core` (`dashboard.rs`), fixed in code, with the feature that must be on and, if any, the permission the role must hold on top of `dashboard.view`. `widgets_for(role, entitlements)` decides the list with `Role::allows` and `Entitlements::is_enabled`. The UI never decides which widgets a user sees.
2. A widget is added by the milestone that records its data, with a test. Release builds have no widgets until then. Debug builds have one sample widget with no data, behind the debug-only `test.sample_feature`; release builds contain neither the Rust widget nor its component, and `npm run check:dist` fails if the component reaches the app build.
3. Every value a widget shows, including any amount or total, comes from Rust already computed and formatted. The UI only draws it.

### Command

4. `get_dashboard` is a guarded command: feature `dashboard.overview`, permission `dashboard.view`, so every role may run it (decision 0006). It returns today's date in Philippine time (`YYYY-MM-DD` and in words, such as `Friday, 18 December 2026`, always English) and the widget list. In this version it reads and changes no data and writes no audit entry, so it also works in a read-only session.
5. `get_dashboard` is not activity, like `get_session` (decision 0008, rule 5): opening or refreshing the dashboard does not keep an idle session open. It is not allowed before a forced password change.

### Host and refresh

6. The host draws each listed widget whose key it knows, in a titled frame that belongs to the dashboard, not the component kit. It skips keys it does not know. It shows an empty state when there are no widgets, and a command's error with a Retry button. An ended session locks the screen through the session store.
7. The dashboard asks `get_dashboard` again when it opens, when the window comes back into focus, and when the refresh hook fires. A screen that saves or posts something calls `notifyDataChanged()` after the command succeeds. The hook carries no data. There is no timer.

## Consequences

- Each data milestone adds its `Widget` (feature, permission, test), its data to `DashboardInfo` or its own guarded command, and its component in `src/lib/dashboard/widgets.ts`.
- Every posting screen calls `notifyDataChanged()` after a successful post.
- Adding a timed refresh, or making a dashboard read count as activity, needs a new decision.
