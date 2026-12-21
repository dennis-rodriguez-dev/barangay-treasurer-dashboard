# Performance log

Measurements on the developer's own hardware, which CI cannot make ([testing.md](testing.md), "What still needs the developer"). Each milestone's verification adds a row. Measure in the disposable development profile only ([decision 0005](decisions/0005-testing-workflow-and-dev-profile.md)), never with the real database.

## How to measure

| Measure | How | Target |
| --- | --- | --- |
| Argon2id hashing time | `cargo run --release -p treasurer-core --example argon2_timing` (opens no database, reads no key). Record the median | About 500 ms (accepted range printed by the tool) |
| Database open time | Shown under "Database details" on the Login screen: "Opened in … ms" | Under 200 ms ([decision 0002](decisions/0002-database-encryption-key.md)) |
| Cold start | With the app already built once, from the moment the console prints `Running target\debug\…` to the Login screen being usable, with a stopwatch. This is a debug build, so it is an upper bound for the release build ([remaining M1 plan](../milestones/M1-foundation-plan.md), D6) | Under 5 s |
| Idle memory | Task Manager, Details tab, after 1 minute idle on the Dashboard: add the Memory (private working set) of the app's process and every `msedgewebview2.exe` process it started (the app's group on the Processes tab shows the total) | Recorded; no limit set for M1 |

If the debug cold start exceeds 5 s, measure a release build under a separate Windows user before deciding anything (D6).

## Results

| Date | Milestone | PC (CPU, RAM, Windows) | Build | Argon2id median | Database open | Cold start | Idle memory | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-18 | M1-05 | Developer's Windows PC | release (timing tool) | about 460 ms (estimated from 3 passes) | | | | From [decision 0006](decisions/0006-authentication-sessions-and-roles.md) |
| Pending | M1-16 | | debug, disposable profile | | | | | Consolidated Windows session on the Part 3 PR |
