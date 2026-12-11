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

Install everything in one go (PowerShell as Administrator), if not already installed:

```powershell
winget install Git.Git OpenJS.NodeJS.LTS Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

## First-time setup

```powershell
git clone https://github.com/dennis-rodriguez-dev/barangay-treasurer-dashboard.git
cd barangay-treasurer-dashboard
npm install
rustup toolchain install
```

`rustup toolchain install` reads `rust-toolchain.toml` and installs the pinned Rust version with rustfmt and clippy. It needs internet once.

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
| Rust business-crate tests | `cargo test -p treasurer-core -p treasurer-storage` |
| Rust format | `cargo fmt --all` |
| Rust lint | `cargo clippy -p treasurer-core -p treasurer-storage --all-targets -- -D warnings` |
| Everything CI runs | `npm run lint && npm run format:check && npm run check && npm run build && cargo fmt --all --check && cargo clippy -p treasurer-core -p treasurer-storage --all-targets -- -D warnings && cargo test -p treasurer-core -p treasurer-storage` |

The installer produced by `npx tauri build` is unsigned during MVP development. Windows SmartScreen may warn on first run; choose "More info" then "Run anyway" on your own PC only. See [../deferred-commercial-release/code-signing.md](../deferred-commercial-release/code-signing.md).

## Troubleshooting

- **`link.exe` not found or MSVC errors:** the C++ Build Tools workload is missing. Re-run the Build Tools installer and add "Desktop development with C++".
- **First `npx tauri dev` is slow:** the first Rust build compiles all dependencies. Later builds are incremental.
- **Port 5173 in use:** another Vite dev server is running. Close it, or stop the other process. The port is fixed (`strictPort`) because the Content Security Policy and Tauri `devUrl` expect it.
- **Rust build output:** the workspace builds into `target/` at the repository root (no longer `src-tauri/target/`). An old `src-tauri/target/` folder can be deleted.
- **Content Security Policy errors in the dev tools console:** the UI tried to load something from outside the app (a CDN, remote font or image). Bundle the asset instead.
