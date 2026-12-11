# Development setup (Windows)

This project uses **npm**. pnpm and yarn are not used; do not commit their lockfiles.

## Prerequisites

| Tool | Version | Check with |
| --- | --- | --- |
| Windows | 10 (22H2) or 11, 64-bit | `winver` |
| Git | current | `git --version` |
| Node.js | 22 LTS (see `.nvmrc`) | `node --version` |
| npm | bundled with Node.js | `npm --version` |
| Rust | stable, via rustup | `rustc --version` and `cargo --version` |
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
```

## Everyday commands

| Purpose | Command |
| --- | --- |
| Run the desktop app with hot reload | `npx tauri dev` |
| Run only the web UI in a browser (no Rust) | `npm run dev` |
| Type-check the UI | `npm run check` |
| Build the web UI only | `npm run build` |
| Build the Windows installer | `npx tauri build` |
| Rust tests (from `src-tauri/`) | `cargo test` |

The installer produced by `npx tauri build` is unsigned during MVP development. Windows SmartScreen may warn on first run; choose "More info" then "Run anyway" on your own PC only. See [../deferred-commercial-release/code-signing.md](../deferred-commercial-release/code-signing.md).

## Troubleshooting

- **`link.exe` not found or MSVC errors:** the C++ Build Tools workload is missing. Re-run the Build Tools installer and add "Desktop development with C++".
- **First `npx tauri dev` is slow:** the first Rust build compiles all dependencies. Later builds are incremental.
- **Port 5173 in use:** another Vite dev server is running. Close it, or stop the other process.
