# Performance log

Measurements on the developer's own hardware, which CI cannot make ([testing.md](testing.md), "What still needs the developer"). Each milestone's verification adds a row. Measure in the disposable development profile only ([decision 0005](decisions/0005-testing-workflow-and-dev-profile.md)), never with the real database.

## How to measure

| Measure | How | Target |
| --- | --- | --- |
| Argon2id hashing time | `cargo run --release -p treasurer-core --example argon2_timing` (opens no database, reads no key). Record the median | About 500 ms (accepted range printed by the tool) |
| Database open time | On the Login screen, open the "Database OK" panel: "Opened in … ms" | Under 200 ms ([decision 0002](decisions/0002-database-encryption-key.md)) |
| Cold start | With the app already built once, from the moment the console prints `Running target\debug\…` to the Login screen being usable, with a stopwatch. This is a debug build, so it is an upper bound for the release build ([remaining M1 plan](../milestones/M1-foundation-plan.md), D6) | Under 5 s |
| Idle memory | Task Manager, Details tab, after 1 minute idle on the Dashboard: add the Memory (private working set) of the app's process and every `msedgewebview2.exe` process it started (the app's group on the Processes tab shows the total) | Recorded; no limit set for M1 |

If the debug cold start exceeds 5 s, measure a release build under a separate, temporary Windows user before deciding anything (D6), and never from your own Windows account, because a release build ignores the disposable profile and opens the real database. Fingerprint the real database files before and after, then remove the temporary user.

## Results

| Date | Milestone | PC (CPU, RAM, Windows) | Build | Argon2id median | Database open | Cold start | Idle memory | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-18 | M1-05 | Developer's Windows PC | release (timing tool) | about 460 ms (estimated from 3 passes) | | | | From [decision 0006](decisions/0006-authentication-sessions-and-roles.md) |
| 2026-12-24 | M1-16 | Intel Core i5-13420H (13th gen), 24 GB, Windows 11 Home Single Language build 26300 | Argon2id: release (timing tool). Database open, debug cold start and Login screen memory: debug, disposable profile. Release cold start and Dashboard memory: release, temporary Windows account | 125 ms (64 MiB, 1 pass, 1 lane): **outside the 400 to 700 ms range**, too fast | 10.2 ms (integrity check 2.6 ms, audit check 0.2 ms) | **Release: 1.0, 0.8 and 0.5 s** (mean about 0.77 s, stopwatch, approximate): under 5 s. Debug: 6.79 s, over 5 s, so the release build was measured (D6) | **Dashboard: 141.6 MB** (release). Login screen: 123.1 MB (debug). Both include the WebView2 processes | Real database files unchanged (SHA-256), real key still present, temporary account and data removed. Release starts reopened an existing database, without restarting Windows in between. Argon2id kept at 1 pass as an accepted exception ([decision 0006](decisions/0006-authentication-sessions-and-roles.md)) |
