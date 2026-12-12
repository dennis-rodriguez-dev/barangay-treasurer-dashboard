# Solo development policy

This project is built by one independent developer, testing locally, with no paid services unless absolutely required. This policy adapts the approved Phase 0 to that reality without weakening the parts that protect correctness and data.

## Principles

1. **Working MVP first.** Commercial and enterprise steps are documented in [../deferred-commercial-release/](../deferred-commercial-release/) and never block development.
2. **Scope stays fixed.** Only the 18 approved requirements are built. New ideas go to an issue labelled `future-paid-customization`.
3. **Free safety measures are not deferred.** Encryption, migrations, audit log, password hashing, automated tests, the feature registry, and license and update *verification* with development keys are built as planned.

## Phase 0 status for a solo developer

| Phase 0 task | Status | Solo approach |
| --- | --- | --- |
| A1 Governance | Adapted | GitHub Issues and milestones; labels `milestone:M1`… and `future-paid-customization` |
| A2 Domain reference pack | Adapted | Synthetic golden month from public forms; real templates deferred to pilot |
| A3 Hardware test lab | Deferred | See [hardware-test-lab.md](../deferred-commercial-release/hardware-test-lab.md) |
| B1 to B3 Toolchains | Done | Node.js 22 LTS with **npm** (pnpm is not used), Rust stable, MSVC Build Tools. See [setup.md](setup.md). Move to the current Node Active LTS before 1.0. |
| B4 Repository | Done | `dennis-rodriguez-dev/barangay-treasurer-dashboard` (personal repository, permanent source of truth) |
| B5 Branch strategy | Adapted | Short-lived branches and pull requests into `main`; tags for releases; no per-client branches |
| B6 Folder architecture | Done (M1-00) | Keep the scaffold's `src/` (Svelte) and `src-tauri/`; add a Cargo workspace under `crates/` |
| B7 Tauri configuration | Done (M1-00) | Permanent identifier, window defaults, strict CSP, minimal capabilities |
| B8 Svelte project | Done | Strict TypeScript checks added in M1-00 |
| B9 SQLite and SQLCipher | Done (M1-02) | SQLCipher bundled through `rusqlite`; key in Windows Credential Manager ([decision 0002](decisions/0002-database-encryption-key.md)) |
| B10 Migration framework | Done (M1-03) | Own small runner, numbered SQL files, safety copy first ([decision 0003](decisions/0003-migrations-and-safety-copies.md)) |
| B11 Environment profiles | Later | Dev profile only for now; pilot and stable profiles added with licensing and updates (M9) |
| C1 to C5 Standards | Done (M1-00) | [standards.md](standards.md); enforced by CI |
| D1 to D5 Architecture plans | Adapted | The approved roadmap is the plan; details recorded per milestone |
| D6 Key ceremony | Split | Development keys now (free); production ceremony deferred |
| E1 CI pipeline | Done (M1-00) | GitHub Actions on Linux runners for every push to main and every PR; Windows installer build on tags or manual runs |
| E2 Code signing | Deferred | See [code-signing.md](../deferred-commercial-release/code-signing.md) |
| E3 Test strategy | Adapted | Unit, golden-month, migration and permission tests in CI |
| E4 Release strategy | Adapted | Semantic versions and tags; release hosting deferred |

## Branch and commit workflow

- `main` always builds and passes tests.
- Work on `feat/<milestone>-<short-name>` or `fix/<short-name>` branches.
- Open a pull request into `main` for every change, even when working alone, so CI runs and history stays reviewable.
- Use short, imperative commit messages with the task ID, for example `M1-02: open encrypted database`.
- Tag releases as `vMAJOR.MINOR.PATCH`.
- Branch protection rules may not be available for private repositories on GitHub's free plan. Follow the rule by habit until it can be enforced.

## Self-review checklist (every pull request)

- [ ] Maps to an approved requirement and a roadmap task ID
- [ ] Money uses the Money type (whole centavos); no floating-point amounts
- [ ] Business rules live in `crates/`, not in Svelte components
- [ ] Every new command checks the feature first, then the permission
- [ ] Every data change writes an audit entry in the same transaction
- [ ] Schema changes are a new migration; no shipped migration was edited
- [ ] Tests added or updated; CI is green
- [ ] No secrets, keys or real barangay data committed
- [ ] Manual notes updated if a screen changed

## Data rule

Use synthetic data only. Never put real barangay records on the development PC or in the repository.
