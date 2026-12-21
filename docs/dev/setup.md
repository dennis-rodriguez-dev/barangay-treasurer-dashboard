# Development setup (Windows)

This project uses **npm**. pnpm and yarn are not used; do not commit their lockfiles.

## Prerequisites

| Tool | Version | Check with |
| --- | --- | --- |
| Windows | 10 (22H2) or 11, 64-bit | `winver` |
| Git | current | `git --version` |
| Node.js | 22 LTS (see `.nvmrc`) | `node --version` |
| npm | bundled with Node.js | `npm --version` |
| Rust | pinned in `rust-toolchain.toml` (1.100.1), via rustup | `rustc --version` (run inside the repository) |
| Microsoft C++ Build Tools | "Desktop development with C++" workload | Installed through the Visual Studio Installer |
| WebView2 Runtime | preinstalled on Windows 10 and 11 | Listed in Settings > Apps |
| Strawberry Perl | current | `perl -v` (should mention Strawberry Perl) |

Install everything in one go (PowerShell as Administrator), if not already installed:

```powershell
winget install Git.Git OpenJS.NodeJS.LTS Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install StrawberryPerl.StrawberryPerl
```

Strawberry Perl is needed because the encrypted database (SQLCipher) is built together with its own copy of OpenSSL, and OpenSSL's Windows build scripts run on Perl. Run builds from PowerShell or Command Prompt, not Git Bash: Git Bash puts its own Perl first, which cannot build OpenSSL for MSVC. The first build after M1-02 takes a few extra minutes while OpenSSL compiles; later builds reuse it.

## First-time setup

```powershell
git clone https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard.git
cd barangay-treasurer-dashboard
npm install
rustup toolchain install
npx playwright install chromium
```

`rustup toolchain install` reads `rust-toolchain.toml` and installs the pinned Rust version with rustfmt and clippy. `npx playwright install chromium` downloads the browser the UI tests use (part of `npm run verify`); it is a test tool only and is never part of the app. Both need internet once.

## Everyday commands

| Purpose | Command |
| --- | --- |
| Run the desktop app with hot reload | `npx tauri dev` |
| Run only the web UI in a browser (no Rust) | `npm run dev` |
| Type-check the UI | `npm run check` |
| Lint the UI | `npm run lint` (auto-fix: `npm run lint:fix`) |
| Format the UI | `npm run format` (check only: `npm run format:check`) |
| Build the web UI only | `npm run build` |
| Build the Windows installer | `npx tauri build` |
| Everything CI's Linux jobs run, in one command | `npm run verify` |
| UI tests (Playwright, keyboard and 1366 × 768 layout, commands replaced by a synthetic stand-in) | `npm run test:ui` |
| Rust business-crate tests | `cargo test -p treasurer-core -p treasurer-storage` |
| Windows Credential Manager tests (disposable test credentials; never touches the real key; CI runs these on every PR) | `cargo test -p treasurer-storage --test windows_credential_manager -- --ignored --test-threads=1` |
| Measure database open time (release build) | `cargo test -p treasurer-storage --release --test encrypted_database -- --ignored --nocapture` |
| Rust format | `cargo fmt --all` |
| Rust lint | `cargo clippy -p treasurer-core -p treasurer-storage --all-targets -- -D warnings` |
| Manual Windows check in a disposable profile (fingerprints your real database and key, then confirms they are unchanged) | `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\windows-check.ps1` |
| The same, with synthetic Administrator and Treasurer accounts to log in with | `... windows-check.ps1 -WithAccounts` |
| Run the app with a throwaway database and key (debug builds only) | `$env:BTD_DEV_PROFILE = "check"; npx tauri dev` |

The installer produced by `npx tauri build` is unsigned during MVP development. Windows SmartScreen may warn on first run; choose "More info" then "Run anyway" on your own PC only. See [../deferred-commercial-release/code-signing.md](../deferred-commercial-release/code-signing.md).

## Local database (development)

The app keeps its encrypted database at `%LOCALAPPDATA%\ph.dennisrodriguez.barangaytreasurer\treasurer.db` and its key in Windows Credential Manager as `ph.dennisrodriguez.barangaytreasurer/database-key`. `npx tauri dev` and an installed build use the same database and key on your PC. Use synthetic data only. See [decision 0002](decisions/0002-database-encryption-key.md).

For manual checks, use a **disposable development profile** instead, so the real development database and key are never touched: `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\windows-check.ps1`, or `$env:BTD_DEV_PROFILE = "check"` before `npx tauri dev` (debug builds only). See [testing.md](testing.md) and [decision 0005](decisions/0005-testing-workflow-and-dev-profile.md).

To start over with a fresh database on your development PC, delete **both** the file and the key, with the app closed:

```powershell
Remove-Item "$env:LOCALAPPDATA\ph.dennisrodriguez.barangaytreasurer\treasurer.db*"
cmdkey /delete:ph.dennisrodriguez.barangaytreasurer/database-key
```

If `cmdkey` reports that the credential was not found, open Control Panel > Credential Manager > Windows Credentials and remove `ph.dennisrodriguez.barangaytreasurer/database-key` there.

Deleting only the file gives "The database file is missing…" and deleting only the key gives "…its encryption key was not found…". Both are deliberate: the app never replaces a database it cannot open with an empty one.

### Schema upgrades and safety copies

On every start the app brings the database schema up to date with the migrations in `crates/storage/migrations/` ([decision 0003](decisions/0003-migrations-and-safety-copies.md)). Before upgrading a database that holds anything, it saves a verified copy in `%LOCALAPPDATA%\ph.dennisrodriguez.barangaytreasurer\safety-copies\`, named `treasurer-v<old version>-<UTC time>.db`. The status line in the app shows the schema version and where the copy went.

- The app never deletes safety copies. Old ones can be removed by hand with the app closed. Remove them too when starting over with a fresh database, because they can only be opened with the key you are deleting.
- A file ending in `.partial` is an unfinished copy left by an interrupted start. It is never used and can be deleted.
- `treasurer.db-wal` and `treasurer.db-shm` hold recent committed changes until SQLite folds them into `treasurer.db` (on a clean close or automatically). Never delete, move or copy them separately from `treasurer.db`; always back up and restore all three files together, with the app closed. Stopping `npx tauri dev` with Ctrl+C skips the clean close, so the WAL stays until the next clean close. That is safe, but close the app with its window button when you can.
- To add a migration: create the next numbered `.sql` file, add it to `MIGRATIONS` in `crates/storage/src/migrations.rs`, then refresh the schema snapshot and update [database-schema.md](database-schema.md):

```powershell
$env:UPDATE_EXPECTED_SCHEMA = "1"; cargo test -p treasurer-storage --test migrations schema_matches_the_committed_snapshot; Remove-Item Env:UPDATE_EXPECTED_SCHEMA
```

## Troubleshooting

- **`link.exe` not found or MSVC errors:** the C++ Build Tools workload is missing. Re-run the Build Tools installer and add "Desktop development with C++".
- **OpenSSL build fails (`perl` errors, "This perl implementation doesn't produce Windows like paths", or `nmake` not found):** install Strawberry Perl, open a new PowerShell window so `PATH` is refreshed, and build from PowerShell rather than Git Bash. Check with `where.exe perl`: the Strawberry Perl path must be listed first.
- **First `npx tauri dev` is slow:** the first Rust build compiles all dependencies. Later builds are incremental.
- **Port 5173 in use:** another Vite dev server is running. Close it, or stop the other process. The port is fixed (`strictPort`) because the Content Security Policy and Tauri `devUrl` expect it.
- **Rust build output:** the workspace builds into `target/` at the repository root (no longer `src-tauri/target/`). An old `src-tauri/target/` folder can be deleted.
- **Content Security Policy errors in the dev tools console:** the UI tried to load something from outside the app (a CDN, remote font or image). Bundle the asset instead.
