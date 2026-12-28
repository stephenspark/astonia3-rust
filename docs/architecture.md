# Architecture & Conventions

Detailed repository layout, runtime architecture, and content conventions for `astonia3-modded`.

## Crate & Asset Layout

- **`astonia_proto/`** — Shared pure-Rust wire-protocol & transport crate:
  - Grid/tick constants (`DIST = 60`, `MAPDX = 121`, `TICKS = 60`, `SV_TICKRATE = 54`, `ticks_from_legacy`), `CL_*`/`SV_*` opcodes, `MF_*`/`IF_*` flags, `AUTO_LOOT_*` modes (`0..=3`), `WorldRates`.
  - Authenticated encrypted transport (`src/crypto.rs`): Protocol v2 (`HANDSHAKE_MAGIC = [0xA3, 0xE1, 0x02, 0x00]`) combining ephemeral `X25519`, long-term server `Ed25519` identity keys (`ServerIdentityKey`), transcript signing, `ServerKeyPolicy` (`Pinned` / `ASTONIA_SERVER_PUBKEY` / SSH-style TOFU in `known_servers.dat`), and zero-copy in-place `ChaCha20-Poly1305` AEAD framing (`encrypt_frame_into`).
- **`astonia_server/`** — Pure-Rust 60 Hz game server:
  - Embedded SQLite via `rusqlite` (`bundled`, WAL mode, rolling backups) behind a `Store` trait (`src/db/`), non-blocking `DbWorker` saves (`save_character_async_or_sync`), and 2-thread `AuthWorker` for off-tick Argon2id auth.
  - Multi-zone world (`src/zones.rs` with async background preloading of all 36 zones, `src/world/`), spatial `npc_pos` / `npc_by_cn_map` queries, compact `opaque_items` / `timed_items` / `balltrap_positions` indices, AI companion (`src/companion.rs`), declarative TOML quest engine (`src/quests.rs`), `zone.toml` + zlib-compressed `tiles.bin.z` loader with A\* pathfinding & symmetric shadowcasting FOV (`src/map.rs`), TOML templates (`src/templates.rs`), items/tooltips/filter classifier (`src/items.rs`), reconnect-safe rate limiters & persistent cooldowns (`src/security.rs`), and command-boundary-aligned TCP/zlib frame encoder with buffered per-session outbound queues (`src/wire/`, `src/session.rs`).
- **`data/quests/`** — Declarative TOML quest configs (`starter.toml`, `cameron.toml`, `aston.toml`, `world_regions.toml`, etc.), hot-reloadable with `/reloadquests`.
- **`data/zones/`** — 36 zones (`zone.toml` metadata/spawns, zlib-compressed `A3MP` `tiles.bin.z`, `items.toml`, `chars.toml`) plus `generic/` templates (~6.6 MB total).
- **`astonia_client/`** — Pure-Rust 64-bit cross-platform client (`Astonia3(.exe)`) with `winit 0.30`, `fontdue`, `wgpu` (`Backends::PRIMARY`: Vulkan/DX12/Metal) HDR rendering, `cpal` audio, and Windows exe icon resources (`res/`). Zero C runtime files, zero SDL2, zero CMake.
  - `src/display/` — sprite/image cache (`cache.rs`), color blending (`color.rs`), bitmap text/chat buffer (`text.rs`), viewport/aspect/fullscreen bridge (`window.rs`).
  - `src/gui/` — actions & two-step Junk confirmation (`actions.rs`), chat/slash commands (`cmd.rs`), platform-agnostic input handlers, keybind dispatch & `GameLoop` (`event_loop.rs`), per-frame draw & perf (`frame.rs`), HUD (`hud.rs`), layout (`layout.rs`), isometric math (`math.rs`), panels (`panels.rs`), picking (`pick.rs`), popups (`popups.rs`), state (`state/`), silent FIFO hover tooltips & equipped gear comparison (`tooltip.rs`, `tooltip_tests.rs`).
  - `src/game/` — display list & map-gen-gated RT/minimap builder (`display_list.rs`), help (`help.rs`), map/minimap (`map.rs`), speech bubbles/nameplates (`overlays.rs`), world scene builder (`scene_build.rs`).
  - `src/net/` — non-blocking background TCP/SOCKS4/Ed25519-X25519 handshake & `WORLD`/`NET`/`SYNC`/`VITALS`/`CON`/`LOOK`/`PLAYER_STATE` (`mod.rs`), protocol builders (`protocol.rs`), server packet handlers (`server_dispatch.rs`, `server_effects.rs`, `server_map.rs`, `server_state.rs`).
  - `src/renderer/` — `wgpu` HDR pipeline (`mod.rs`, `init.rs`, `scene/`, `ui/{mod,actions,cards,companion,drawers,f12,frame,hud,login,widgets}.rs`, `tests.rs`) and `src/shaders.wgsl`.
  - `src/sprite/` — sprite transforms (`mod.rs`, `anim.rs`, `char_sprite.rs`).
  - Root core files: `app.rs`, `atlas.rs`, `audio.rs` (async `"audio-loader"` worker + lock-free/try_lock real-time `cpal` mixer), `autotest.rs`, `font.rs`, `font_data.rs`, `lib.rs`, `log.rs`, `login.rs`, `main.rs`, `particles.rs`, `platform.rs`, `questlog.rs`, `skill.rs`, `sprite_loader.rs`, `upscale.rs` (`gfx_hd/` cache-first loader & RGBA conversion), `util.rs` (`ModernSettings` & `Keybinds` persistence in `astonia_settings.ini`).
- **`assets/`** — Client runtime & embedded assets: `.pak` sprite archives (`gfx/`), 687 tracked HD PNG sprite replacements (`gfx_hd/`), 25 embedded UI/cursor/icon PNGs (`ui/`), and `sound.pak`.

## Code & Content Conventions

- **Formatting & TOML:** Stable `rustfmt.toml` (`newline_style = "Auto"` preserves CRLF/LF) and `.taplo.toml` govern `.rs` and `.toml` (including `data/quests/*.toml`; `data/zones/**` is excluded so formatting stays fast). The one-time bulk reformat commit is recorded in `.git-blame-ignore-revs`.
- **Dependency audit & updates:** `deny.toml` (v2 schema) governs `cargo xtask deny` across all 4 crates. It runs in `.github/workflows/ci.yml` on pushes/PRs and weekly on schedule (plus `workflow_dispatch`) in `.github/workflows/audit.yml`. `.github/dependabot.yml` tracks weekly grouped updates for `cargo`, `docker` (`Dockerfile`), and `github-actions`.
- **Unit tests:** Use sibling test files (`foo_tests.rs` wired via `#[cfg(test)] #[path = "foo_tests.rs"] mod tests;`) matching `autotest_tests.rs`, `platform_tests.rs`, `display/text_tests.rs`, `display/window_tests.rs`, `gui/math_tests.rs`, `gui/cmd_tests.rs`, `gui/tooltip_tests.rs`, `net/protocol_tests.rs`, `net/server_state_tests.rs`, `net/unique_tests.rs`, `skill_tests.rs`, and `renderer/tests.rs`.
- **State management:** Keep client globals in cohesive `thread_local!` `Cell`/`RefCell` structs (zero `static mut` across all 4 crates). Release `RefMut` borrows before calling functions that may touch the same global, and avoid assigning fields on `Copy` accessor return values (use `with_foo(|x| ...)`). Do not reintroduce mirror raw pointers alongside `Vec<T>` backing stores.
- **Art & scaling:** Do not reintroduce AI/CPU/WGSL upscalers. Use native `wgpu` scaling; custom replacement art goes in `assets/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`).
  - **Check `sprite/anim.rs` before replacing `59xxx` map tiles:** Many `59xxx` tile IDs in zone maps are virtual aliases remapped onto real `12xxx`/`14xxx`/`20xxx` `.pak` sprites (e.g., `59108..=59116` → `12090..=12098`, `59744..=59761` → `20797..=20814`).
  - **Atlas cap:** `ATLAS_MAX_SPRITE = 512` (`2048×2048` atlas pages). Keep HD ground tiles `<= 256px` and tall props `<= 512px`.
- **Quests & World Rates (`astonia_server`):**
  - Put quests in declarative TOML files under `data/quests/`, not hardcoded code.
  - Default `WorldRates`: `exp_multiplier = 1`, `gold_multiplier = 1`, `military_multiplier = 1`, `player_speed_bonus = 0` (vanilla); keep `skill_max = 500`, `auto_vip = true`, and `no_fog_of_war = true` (QoL defaults). Editable live for admins in `F12` → `4. Dev & Rates`.
- **Line endings:** Some files use CRLF and some use LF. Preserve each file's existing line endings to avoid noisy full-file diffs.
