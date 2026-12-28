# AGENTS.md

Guidance for coding agents working in `astonia3-modded`.

## Repo Overview

- **`astonia_proto/`** — Shared wire-protocol constants, opcodes, `WorldRates`, and Ed25519-authenticated X25519 + ChaCha20-Poly1305 transport.
- **`astonia_server/`** — Pure-Rust 60 Hz SQLite/TOML server (36 zones, async `AuthWorker` / `DbWorker` / zone preloader, spatial NPC & item indices, AI companion, clans, mail, buyback, auto-loot filters).
- **`astonia_client/`** — Pure-Rust 64-bit cross-platform `wgpu` HDR client (`winit 0.30`, `fontdue`, `cpal`, zero C/SDL2/CMake).
- **`data/` & `assets/`** — Declarative TOML quests (`data/quests/`), 36 zones (`data/zones/`), `.pak` archives, 1,700+ HD PNG overrides (`assets/gfx_hd/`), and 25 UI PNGs (`assets/ui/`).
- **`xtask/`** — Repo build, check, fmt, lint, deny, test, verify, QA, and server runner.

Deep-dive reference docs (read before touching the relevant area):
- [docs/architecture.md](docs/architecture.md) — Full module map, art/atlas rules, state conventions, and `WorldRates` defaults.
- [docs/qa-workflow.md](docs/qa-workflow.md) — Git hooks (`lefthook.yml`), cross-platform CI, and headless visual QA harness (`MOAC_HIDDEN=1` / `MOAC_AUTOTEST`).
- [docs/gotchas.md](docs/gotchas.md) — Hard-won protocol, security, lighting, picking, tooltip, and cross-platform invariants.

## Build, Test & Run

Always run from the repository root (`fmt`, `lint`, `deny`, and `verify` require `taplo-cli` and `cargo-deny` on `PATH`):

```powershell
cargo xtask build [--dev]              # Compiles Astonia3(.exe) to repo root (close running exe first)
cargo xtask check                      # Fast `cargo check --all-targets` across all 4 crates
cargo xtask test [--release] [filter]  # Runs client unit tests (parallel by default)
cargo xtask test-server                # Runs `astonia_proto` + `astonia_server` unit tests
cargo xtask fmt [--check]              # Formats (or checks) all 4 Rust crates + TOML files via taplo
cargo xtask lint                       # Runs clippy --all-targets -D warnings across all 4 crates + taplo check
cargo xtask deny                       # Runs cargo-deny audit across all 4 crates
cargo xtask install-hooks              # Installs local Git hooks via lefthook (one-time setup)
cargo xtask verify [--release]         # Runs `fmt --check` + `lint` + `deny` + `xtask` tests + `audit-art --ci` + `test-server` + `test`
cargo xtask audit-art [opts]           # Static HD sprite coverage, wall-axis, lighting & hygiene gate (--ci, --changed, --sheet)
cargo xtask play [-server h:p]         # Launches Astonia3(.exe) (default 127.0.0.1:5556)
cargo xtask qa [opts] [png]            # Silent headless QA (--tour [--zone N] [--ab], --mage, --server h:p, --wait ms, --script s)
cargo xtask server-rs [--dev] [args]   # Builds & runs pure-Rust SQLite server (no Docker)
cargo xtask server                     # Builds and starts pure-Rust server via Docker Compose
```

## Definition of Done

Before pushing or opening/updating a pull request, complete all applicable items **locally** (do not wait on CI to catch formatting, lint, test, or build failures):

1. **Workspace verification (required on every PR):**
   - `cargo xtask fmt --check` — Rust (`rustfmt` edition 2024) + TOML (`taplo fmt --check`)
   - `cargo xtask lint` — `clippy --workspace --all-targets -- -D warnings` (0 warnings) + `taplo check`
   - `cargo xtask deny` — `cargo-deny` (`advisories`, `bans`, `licenses`, `sources` all ok)
   - `cargo test -p xtask` — all `xtask` unit tests pass
   - `cargo xtask audit-art --ci` — 100% Cameron coverage, global floor, and 0 HD art quality regressions
   - `cargo xtask test-server` — all `astonia_proto` + `astonia_server` unit tests pass
   - `cargo xtask test` — all `astonia_client` unit tests pass (including `validate_all_wgsl_pipelines_and_uniform_layouts`)
   - *(Shortcut: `cargo xtask verify` runs all of the above in one command.)*
2. **Binary link check:** Run `cargo build -p astonia_client` whenever touching `astonia_client/`, `astonia_proto/`, `Cargo.toml`, or `Cargo.lock`.
3. **Docker check (when touching `Dockerfile` or server startup):** Verify the container builds and boots cleanly (`docker build` + startup smoke check matching `.github/workflows/ci.yml`) when Docker is available locally.
4. **Headless visual QA (when touching UI, rendering, shaders, fog-of-war, camera, tooltips, or art):** Run `cargo xtask qa --tour --zone 1` (or targeted `MOAC_AUTOTEST`) and visually inspect the captured PNG/tour sheet via `read_file` (see [docs/qa-workflow.md](docs/qa-workflow.md)).
5. **Regression tests:** Add or update sibling unit tests (`*_tests.rs`) for every bug fix, security invariant, performance invariant, or new feature.
6. **Documentation & PR hygiene:**
   - Keep `README.md`, `AGENTS.md`, and `docs/*.md` up to date whenever behavior, controls, settings, commands, security, or architecture changes. Keep `AGENTS.md` concise by placing detailed reference docs in `docs/*.md`.
   - Ensure the **PR title and description** accurately and self-containedly summarize all changes (and update them whenever follow-up commits are pushed to the PR).
7. **Clean working tree:** No leftover `autotest.log`, temporary PNGs, or `.db*`/`.dat`/`.key` artifacts outside `scratch/`.

## Core Agent Conventions

- **Keep 0 compiler errors and 0 warnings** across all 4 crates (`clippy -D warnings`).
- **No hard-coded passwords or cryptographic values (even in tests):** CodeQL scans `#[cfg(test)]` targets (`rust/hardcoded-cryptographic-value`). Never pass string literals or fixed byte arrays as passwords, keys, seeds, or nonces (e.g. to `create_character`, `authenticate`, `seed_qa_accounts`, or crypto helpers) — generate them at runtime with `getrandom::fill`.
- **Code search & navigation:** Prefer the repo-scoped `rust-analyzer` MCP tools (`rust-analyzer_lsp`) for Rust semantic navigation, hover types/docs, definitions, references, rename previews, and diagnostics. Use `rg <pattern> <path>` (always passing an explicit path) for non-Rust text searches.
- **Git workflow:** Commit in clean, logical chunks; run `git add`, `git commit`, and `git push` as separate unchained commands.
