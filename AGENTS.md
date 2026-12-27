# AGENTS.md

Guidance for coding agents working in `astonia3-modded`.

## Repo Layout

- **`astonia_proto/`** — Shared pure-Rust wire-protocol crate (`DIST = 60`, `MAPDX = 121`, `TICKS = 60`, `SV_TICKRATE = 54`, `ticks_from_legacy`, `CL_*`/`SV_*` opcodes, `MF_*` flags, `xor_password`, `WorldRates`).
- **`astonia_server/`** — Pure-Rust server: embedded SQLite via `rusqlite` (`bundled`, WAL mode, rolling backups, no domains/shards/mirrors) behind a `Store` trait (`src/db.rs`), items & tooltips (`src/items.rs`), multi-zone world (`src/zones.rs`, `src/world.rs`), AI companion (`src/companion.rs`), declarative TOML quest engine (`src/quests.rs`), `zone.toml` + zlib-compressed `tiles.bin.z` loader with A\* pathfinding & Bresenham LOS (`src/map.rs`), TOML item/char template loader (`src/templates.rs`), command-boundary-aligned TCP/zlib frame encoder with optional fog-of-war & dynamic lighting (`src/wire.rs`), and 60 Hz loop (`src/main.rs`).
- **`data/quests/`** — Declarative TOML quest configs (`starter.toml`, `cameron.toml`, `aston.toml`, `world_regions.toml`), hot-reloadable with `/reloadquests`.
- **`data/zones/`** — 36 zones (`zone.toml` metadata/spawns, zlib-compressed `A3MP` `tiles.bin.z`, `items.toml`, `chars.toml`) plus `generic/` templates loaded by `astonia_server` (~6.6 MB total).
- **`astonia_client/`** — Pure Rust 64-bit cross-platform client (`Astonia3(.exe)`) with `winit 0.30`, `fontdue`, `wgpu` (`Backends::PRIMARY`: Vulkan/DX12/Metal) HDR rendering, `cpal` audio, and Windows exe icon resources (`res/`). Zero C runtime files, zero SDL2, zero CMake.
  - `src/display/` — sprite/image cache (`cache.rs`), color blending (`color.rs`), bitmap text/chat buffer (`text.rs`), viewport/aspect/fullscreen bridge (`window.rs`).
  - `src/gui/` — actions (`actions.rs`), chat/slash commands (`cmd.rs`), platform-agnostic input handlers & `GameLoop` (`event_loop.rs`), per-frame draw & perf (`frame.rs`), HUD (`hud.rs`), layout (`layout.rs`), isometric math (`math.rs`), panels (`panels.rs`), picking (`pick.rs`), popups (`popups.rs`), state (`state.rs`), silent FIFO item hover tooltips (`tooltip.rs`, `tooltip_tests.rs`).
  - `src/game/` — display list (`display_list.rs`), help (`help.rs`), map/minimap (`map.rs`), speech bubbles/nameplates (`overlays.rs`), world scene builder (`scene_build.rs`).
  - `src/net/` — TCP/zlib connection & `WORLD`/`NET`/`SYNC`/`VITALS`/`CON`/`LOOK`/`PLAYER_STATE` (`mod.rs`), protocol builders (`protocol.rs`), server packet handlers (`server_dispatch.rs`, `server_effects.rs`, `server_map.rs`, `server_state.rs`).
  - `src/renderer/` — `wgpu` HDR pipeline (`mod.rs`, `init.rs`, `scene.rs`, `ui/{mod,companion,drawers,f12,frame,hud,login,widgets}.rs`, `tests.rs`) and `src/shaders.wgsl`.
  - `src/sprite/` — sprite transforms (`mod.rs`, `anim.rs`, `char_sprite.rs`).
  - Root core files: `app.rs` (`winit::application::ApplicationHandler`), `atlas.rs`, `audio.rs`, `autotest.rs`, `font.rs` (`fontdue`), `font_data.rs`, `lib.rs`, `log.rs`, `login.rs`, `main.rs`, `particles.rs`, `platform.rs` (`winit` window/input/modifier/cursor bridge), `questlog.rs`, `skill.rs`, `sprite_loader.rs`, `upscale.rs` (`gfx_hd/` loader & RGBA conversion only), `util.rs`.
- **`assets/`** — Client runtime & embedded assets: `.pak` sprite archives (`gfx/`), 687 tracked HD PNG sprite replacements (`gfx_hd/`), 25 embedded UI/cursor/icon PNGs (`ui/`), and `sound.pak`.

## Build, Test & Run

Always run from the repository root:

```powershell
cargo xtask build [--dev]              # Compiles Astonia3(.exe) to repo root (release default; --dev for fast iteration)
cargo xtask check                      # Fast `cargo check --all-targets` across all 4 crates (no linking)
cargo xtask test [--release] [filter]  # Runs client unit tests (dev profile + opt-level=2 deps)
cargo xtask test-server                # Runs `astonia_proto` + `astonia_server` unit tests
cargo xtask fmt [--check]            # Formats (or checks) all 4 Rust crates + TOML files via taplo
cargo xtask lint                     # Runs clippy --all-targets -D warnings across all 4 crates + taplo check
cargo xtask deny                     # Runs cargo-deny audit across all 4 crates
cargo xtask install-hooks            # Installs local Git hooks via lefthook (one-time setup)
cargo xtask verify [--release]       # Runs `fmt --check` + `lint` + `deny` + `test-server` + `test`
cargo xtask play [-server h:p]         # Launches Astonia3(.exe) (default 127.0.0.1:5556)
cargo xtask qa [opts] [png]            # Silent headless QA (--mage, --server h:p, --wait ms, --script s)
cargo xtask server-rs [--dev] [args]   # Builds & runs pure-Rust SQLite server (no Docker; e.g. --port 5557)
cargo xtask server                     # Builds and starts pure-Rust server via Docker Compose
```

- `fmt`, `lint`, `deny`, and `verify` require `taplo-cli` (`cargo install taplo-cli --locked`) and `cargo-deny` (`cargo install cargo-deny --locked`) on `PATH`.
- **Close `Astonia3.exe` before running `cargo xtask build`**, or the final copy will fail with a file-in-use error.
- Client unit tests run in parallel by default (module state lives in `thread_local!` `Cell`/`RefCell` wrappers rather than `static mut`).
- On Windows, `build.rs` locates `rc.exe` and SDK include dirs directly under `Windows Kits\10`, so `cargo xtask` no longer needs `vcvars64.bat`.
- **Cross-platform CI:** Every pull request and push to `main` runs `cargo check --workspace --all-targets` on `windows-latest` and `macos-latest` (alongside the Linux `ci` and `docker` jobs); run `cargo xtask check` locally for the equivalent fast workspace check. Full cross-platform builds and tests remain available via `workflow_dispatch`.

## Definition of Done

Before pushing or opening a pull request, run all applicable checks **locally** (do not wait on CI to catch formatting, lint, test, or build failures):

1. **Workspace verification (required on every PR):**
   - `cargo xtask fmt --check` — Rust (`rustfmt` edition 2024) + TOML (`taplo fmt --check`)
   - `cargo xtask lint` — `clippy --workspace --all-targets -- -D warnings` (0 warnings) + `taplo check`
   - `cargo xtask deny` — `cargo-deny` (`advisories`, `bans`, `licenses`, `sources` all ok)
   - `cargo test -p xtask` — all `xtask` unit tests pass
   - `cargo xtask test-server` — all `astonia_proto` + `astonia_server` unit tests pass
   - `cargo xtask test` — all `astonia_client` unit tests pass (including `validate_all_wgsl_pipelines_and_uniform_layouts`)
   - *(Shortcut: `cargo xtask verify` runs `fmt --check`, `lint`, `deny`, `test-server`, and `test`; also run `cargo test -p xtask` when touching `xtask/`.)*
2. **Binary link check:** Run `cargo build -p astonia_client` whenever touching `astonia_client/`, `astonia_proto/`, `Cargo.toml`, or `Cargo.lock`.
3. **Docker check (when touching `Dockerfile` or server startup):** Verify the container builds and boots cleanly (`docker build` + startup smoke check matching `.github/workflows/ci.yml`) when Docker is available locally.
4. **Headless visual QA (when touching UI, rendering, shaders, fog-of-war, camera, tooltips, or art):** Capture a headless screenshot (`MOAC_HIDDEN=1` + `MOAC_AUTOTEST`) against a local server and visually inspect it via `read_file`.
5. **Regression tests:** Add or update sibling unit tests (`*_tests.rs`) for every bug fix, performance invariant, or new feature.
6. **Clean working tree:** No leftover `autotest.log`, temporary PNGs, or `.db*`/`.dat` artifacts outside `scratch/`.

## QA & Verification Workflow

- **Local Git hooks (`lefthook.yml`):** Run `cargo xtask install-hooks` once after installing `lefthook` (and `taplo` via `cargo install taplo-cli --locked`).
  - **`pre-commit`** (staged files only, in parallel): runs `rustfmt --edition 2024 --check` on staged `.rs` files (respecting `rustfmt.toml` with `newline_style = "Auto"`) and `taplo fmt --check` + `taplo check` on staged `.toml` files outside `data/zones/**`, blocking commits on any failure.
  - **`pre-push`**: runs `cargo xtask lint`.
  - For full local verification before pushing, run `cargo xtask verify` (which runs `fmt --check`, `lint`, `deny`, `test-server`, and `test`).
- **Always run `cargo xtask test`** (and `cargo xtask test-server` when touching `astonia_proto/` or `astonia_server/`) after code changes, and **add/update sibling unit tests** (`*_tests.rs`) for pure logic and regression fixes.
- **Visual / in-game verification (headless harness):** For UI, rendering, shader, fog-of-war, camera, zoom, chat, tooltip, or art asset changes, run the client headlessly against the local server and inspect the captured PNG via `read_file` before declaring the change done:

```powershell
$env:MOAC_HIDDEN='1'
$env:MOAC_AUTOTEST='wait 2500; shot C:\path\to\scratch\check.png; stats; quit'
$p = Start-Process -FilePath .\Astonia3.exe -ArgumentList '-w','-s','-u','QATest','-p','qatest' -PassThru
$p.WaitForExit(20000) | Out-Null
Get-Content autotest.log
```

  - Always pass `-u QATest -p qatest` (dedicated `sID=3`, `char ID=4` warrior QA account) or `-u QAMage -p qamage` (dedicated `sID=4`, `char ID=5` Lv.23 mage QA account with spells, mana & buffs) so headless runs never kick your active character.
  - Pass `-server 127.0.0.1:5557` to target a separate local `astonia_server` instance (e.g. alongside a running Docker container).
  - `MOAC_HIDDEN=1` keeps the window unshown and skips audio initialization.
  - Supported `MOAC_AUTOTEST` commands (semicolon-separated): `wait <ms>`, `move <dx> <dy>`, `zoom <f32>`, `say <text>`, `drawer <n>`, `popup <color|tutor|tele|look|quests|shop|clear>`, `hover <inv|con|clear> [slot]`, `shot <path.png>`, `stats`, `quit`.
  - Keep verification screenshots in the conversation `scratch/` directory (never commit temporary PNGs to the repo).
  - Cleanly handle `autotest.log` (ignore/delete if untracked outside `scratch/`).

## Code & Architecture Conventions

- **Keep 0 compiler errors and 0 warnings** at every commit across `astonia_proto`, `astonia_server`, `astonia_client`, and `xtask` (`cargo xtask lint` enforces `-D warnings`, and `.agents/plugins/rust-analyzer/mcp_config.json` enables live `check.command=clippy`).
- **Formatting & TOML:** Stable `rustfmt.toml` (`newline_style = "Auto"` preserves CRLF/LF) and `.taplo.toml` govern `.rs` and `.toml` (including `data/quests/*.toml`; `data/zones/**` is excluded so formatting stays fast). The one-time bulk reformat commit is recorded in `.git-blame-ignore-revs`.
- **Dependency audit & updates:** `deny.toml` (v2 schema) governs `cargo xtask deny` across all 4 crates. It runs in `.github/workflows/ci.yml` on pushes/PRs and weekly on schedule (plus `workflow_dispatch`) in `.github/workflows/audit.yml`. `.github/dependabot.yml` tracks weekly grouped updates for `cargo`, `docker` (`Dockerfile`), and `github-actions`.
- **Code search & navigation:**
  - Prefer the repo-scoped `rust-analyzer` MCP tools (`rust-analyzer_lsp`) for Rust semantic navigation, hover types/docs, definitions, references, rename previews, and diagnostics (calling `rust_analyzer_set_workspace` for the target crate first).
  - Use `rg` (ripgrep) instead of PowerShell `Select-String` for fast text searches across non-Rust files (`.wgsl`, `.toml`, `.md`, logs). Always pass an explicit path (e.g., `rg <pattern> .` or `rg <pattern> data/quests`) so `rg` never blocks waiting on stdin in non-interactive shells.
- **Unit tests:** Use sibling test files (`foo_tests.rs` wired via `#[cfg(test)] #[path = "foo_tests.rs"] mod tests;`) matching `autotest_tests.rs`, `platform_tests.rs`, `display/text_tests.rs`, `display/window_tests.rs`, `gui/math_tests.rs`, `gui/cmd_tests.rs`, `gui/tooltip_tests.rs`, `net/protocol_tests.rs`, `net/server_state_tests.rs`, `net/unique_tests.rs`, `skill_tests.rs`, and `renderer/tests.rs`.
- **State management:** Keep client globals in cohesive `thread_local!` `Cell`/`RefCell` structs (zero `static mut` across all 4 crates). Release `RefMut` borrows before calling functions that may touch the same global, and avoid assigning fields on `Copy` accessor return values (use `with_foo(|x| ...)`). Do not reintroduce mirror raw pointers alongside `Vec<T>` backing stores.
- **Art / scaling:** Do not reintroduce AI/CPU/WGSL upscalers. Use native `wgpu` scaling; custom replacement art goes in `assets/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`).
  - **Check `sprite/anim.rs` before replacing `59xxx` map tiles!** Many `59xxx` tile IDs in zone maps are virtual aliases remapped onto real `12xxx`/`14xxx`/`20xxx` `.pak` sprites (e.g., `59108..=59116` → `12090..=12098`, `59744..=59761` → `20797..=20814`).
  - **Atlas cap:** `ATLAS_MAX_SPRITE = 512` (`2048×2048` atlas pages). Keep HD ground tiles `<= 256px` and tall props `<= 512px`.
- **Quests & World Rates (`astonia_server`):**
  - Put quests in declarative TOML files under `data/quests/`, not hardcoded code.
  - Default `WorldRates`: `exp_multiplier = 1`, `gold_multiplier = 1`, `military_multiplier = 1`, `player_speed_bonus = 0` (vanilla); keep `skill_max = 500`, `auto_vip = true`, and `no_fog_of_war = true` (QoL defaults). Editable live in `F12` → `4. World Rates`.
- **Line endings:** Some files use CRLF and some use LF. Preserve each file's existing line endings to avoid noisy full-file diffs.

## Hard-Won Gotchas

- **Server chat color escapes are Latin-1 `0xB0` (`DDT_BYTE`), NOT UTF-8.** Never pass raw `SV_TEXT` bytes through `to_string_lossy()` before `dd_add_text_bytes(&[u8])`, or `0xB0` becomes U+FFFD and literal `c0`/`c1`/`c3`/`c4` codes appear in chat.
- **`CL_TEXT` is length-prefixed**, NOT bare null-terminated: `[CL_TEXT, len_including_nul, bytes..., 0]` (`2 + pkt[1]` total bytes).
- **Light scale is inverted:** `DDFX_BRIGHT = 0` (brightest) to `DDFX_NLIGHT = 15` (darkest). In `CMap`, `rlight == 0` means unseen / out-of-LOS, so `astonia_server` sends `CMF_VISIBLE (16) | 1..=6` (never `15` for lit tiles).
- **Server frame splits must land on command boundaries:** never slice `FrameEncoder`'s pending buffer mid-`SV_MAP11`, or client `prefetch` aborts with `2 PANIC! size=-2`.
- **Hover tooltip suppression:** `gui/tooltip.rs` uses a FIFO queue (`SILENT_TTL_MS = 2000`) because batched server replies can take ~250–350 ms; manual right-click looks call `mark_manual_look()` in `gui/actions.rs` so chat output stays intact.
- **`DIST = 60` (`121×121` grid) is synchronized across client and server** (`astonia_proto::DIST` and `net::server_map::DIST`). `game::display_list::make_quick` iterates the **Manhattan diamond** `|mx - DIST| + |my - DIST| <= DIST`, not the full square.
- **Zoom & mouse picking:** Default and reset zoom is `0.75×` (`0.75×`–`2.0×`). `hd_unproject_world` must stay the exact inverse of `renderer::scene::map_lx`/`map_ly` (`py = 270.0 - VIEW.y_offset as f32 * 0.5`), and `gui/pick.rs` functions (`get_near_ground`, `get_near_item`, `get_near_char`) must use their `(x, y)` args, not raw `INPUT.mousex/y`.
- **Frame pacing:** Keep `LOOP_STATE.next_render_ms` continuous across server ticks in `gui/event_loop.rs`; `GameLoop::step()` returns the next wake `Instant` for `winit`'s `ControlFlow::WaitUntil`.
- **Cross-platform parity:** Clipboard paste uses `arboard` via `platform::read_clipboard_text()`, and client unique-ID persistence uses `unique.dat` on all platforms (`windows-sys` and `raw-window-handle` are no longer direct dependencies). Keep any platform-specific `extern "system"` hooks (such as `app.rs` timer resolution/crash filter) strictly behind `#[cfg(windows)]`.
- **`.gitignore`:** `/game/` is anchored to the repo root so `astonia_client/src/game/mod.rs` remains tracked. `/Astonia3.exe`, `/target/`, `*.db*`, `*.log`, `*.dat`, and `astonia_launcher.ini` are ignored.

## Git Workflow

- Commit and push directly to `main` in clean, logical chunks.
- Run `git add`, `git commit`, and `git push` as separate unchained commands.
