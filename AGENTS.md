# AGENTS.md

Guidance for coding agents working in `astonia3-modded`.

## Repo Layout

- **`Astonia_3_Client/render_rs/`** — Pure Rust 64-bit cross-platform client (`Astonia3(.exe)` / `moac(.exe)`) with `winit 0.30`, `fontdue`, `wgpu` (`Backends::PRIMARY`: Vulkan/DX12/Metal) HDR rendering, and `cpal` audio. Zero C runtime files, zero SDL2, zero CMake.
  - `src/display/` — sprite/image cache (`cache.rs`), color blending (`color.rs`), bitmap text/chat buffer (`text.rs`), viewport/aspect/fullscreen bridge (`window.rs`).
  - `src/gui/` — actions (`actions.rs`), chat/slash commands (`cmd.rs`), platform-agnostic input handlers & `GameLoop` (`event_loop.rs`), per-frame draw & perf (`frame.rs`), HUD (`hud.rs`), layout (`layout.rs`), isometric math (`math.rs`), panels (`panels.rs`), picking (`pick.rs`), popups (`popups.rs`), state (`state.rs`).
  - `src/game/` — display list (`display_list.rs`), help (`help.rs`), map/minimap (`map.rs`), speech bubbles/nameplates (`overlays.rs`), world scene builder (`scene_build.rs`).
  - `src/net/` — TCP/zlib connection & `WORLD`/`NET`/`SYNC`/`VITALS`/`CON`/`LOOK`/`PLAYER_STATE` (`mod.rs`), protocol builders (`protocol.rs`), server packet handlers (`server_dispatch.rs`, `server_effects.rs`, `server_map.rs`, `server_state.rs`).
  - `src/renderer/` — `wgpu` HDR pipeline (`mod.rs`, `init.rs`, `scene.rs`, `ui/{mod,widgets,hud,f12,login,frame}.rs`, `tests.rs`) and `src/shaders.wgsl`.
  - `src/sprite/` — sprite transforms (`mod.rs`, `anim.rs`, `char_sprite.rs`).
  - Root core files: `app.rs` (`winit::application::ApplicationHandler`), `atlas.rs`, `audio.rs`, `autotest.rs`, `font.rs` (`fontdue`), `font_data.rs`, `lib.rs`, `log.rs`, `login.rs`, `main.rs`, `particles.rs`, `platform.rs` (`winit` window/input/modifier/cursor bridge), `questlog.rs`, `skill.rs`, `sprite_loader.rs`, `upscale.rs` (`gfx_hd/` loader & RGBA conversion only), `util.rs`.
- **`Astonia_3_Client/moac/`** — Built `moac.exe`, Windows resources (`resource.rc`, `resource.h`), `res/`, `sound.pak`, and standalone tools (`pak_tool.c`).
- **`Astonia_3_Server/`** — Legacy C game server built inside Docker with MariaDB 10.11. Leave untouched unless the task explicitly targets server gameplay/protocol changes.

## Build, Test & Run

Always run from the repository root:

```powershell
cargo xtask build     # Compiles release Astonia3(.exe) & moac(.exe) on Windows/Linux/macOS
cargo xtask test      # Runs `cargo test --release --lib -- --test-threads=1`
cargo xtask play      # Launches Astonia3(.exe) (127.0.0.1:5556)
cargo xtask qa [png]  # Runs silent headless QA check as QATest
cargo xtask server    # Builds and starts the C server + MariaDB via Docker
```

- **Close `moac.exe` / `Astonia3.exe` before running `cargo xtask build`**, or the final copy will fail with a file-in-use error.
- **Run tests with `--test-threads=1`** (already set in `cargo xtask test`) because modules share `static mut` state structs.
- On Windows, `build.rs` compiles `resource.rc` via `rc.exe`, so `cargo xtask` automatically loads VS Build Tools `vcvars64.bat` when `rc.exe` is not already on `PATH`.

## QA & Verification Workflow

- **Always run `cargo xtask test`** after code changes and **add/update sibling unit tests** (`*_tests.rs`) for pure logic and regression fixes.
- **Visual / in-game verification (headless harness):** For UI, rendering, shader, fog-of-war, camera, zoom, chat, or art asset changes, run the client headlessly against the local server and inspect the captured PNG via `read_file` before declaring the change done:

```powershell
$env:MOAC_HIDDEN='1'
$env:MOAC_AUTOTEST='wait 2500; shot C:\path\to\scratch\check.png; stats; quit'
Push-Location Astonia_3_Client\moac
$p = Start-Process -FilePath .\moac.exe -ArgumentList '-w','-s','-u','QATest','-p','qatest' -PassThru
$p.WaitForExit(20000) | Out-Null
Get-Content autotest.log
Pop-Location
```

  - Always pass `-u QATest -p qatest` (dedicated `sID=3`, `char ID=4` warrior QA account) or `-u QAMage -p qamage` (dedicated `sID=4`, `char ID=5` Lv.23 mage QA account with spells, mana & buffs) so headless runs never kick your active character.
  - `MOAC_HIDDEN=1` keeps the window unshown and skips audio initialization.

  - Supported `MOAC_AUTOTEST` commands (semicolon-separated): `wait <ms>`, `move <dx> <dy>`, `zoom <f32>`, `say <text>`, `shot <path.png>`, `stats`, `quit`.
  - Keep verification screenshots in the conversation `scratch/` directory (never commit temporary PNGs to the repo).
  - Cleanly handle `autotest.log` (ignore/delete if untracked outside `scratch/`).

## Code & Architecture Conventions

- **Keep 0 compiler errors and 0 warnings** at every commit.
- **Unit tests:** Use sibling test files (`foo_tests.rs` wired via `#[cfg(test)] #[path = "foo_tests.rs"] mod tests;`) matching `autotest_tests.rs`, `platform_tests.rs`, `display/text_tests.rs`, `display/window_tests.rs`, `gui/math_tests.rs`, `gui/cmd_tests.rs`, `net/protocol_tests.rs`, `net/server_state_tests.rs`, `net/unique_tests.rs`, `skill_tests.rs`, and `renderer/tests.rs`.
- **State management:** Group globals into cohesive typed structs rather than adding loose `static mut` variables. Do not reintroduce mirror raw pointers alongside `Vec<T>` backing stores.
- **Art / scaling:** Do not reintroduce AI/CPU/WGSL upscalers. Use native `wgpu` scaling; custom replacement art goes in `Astonia_3_Client/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`).
- **Line endings:** Some files use CRLF and some use LF. Preserve each file's existing line endings to avoid noisy full-file diffs.

## Hard-Won Gotchas

- **Server chat color escapes are Latin-1 `0xB0` (`DDT_BYTE`), NOT UTF-8.** Never pass raw `SV_TEXT` bytes through `to_string_lossy()` before `dd_add_text_bytes(&[u8])`, or `0xB0` becomes U+FFFD and literal `c0`/`c1`/`c3`/`c4` codes appear in chat.
- **Light scale is inverted:** `DDFX_BRIGHT = 0` (brightest) to `DDFX_NLIGHT = 15` (darkest). In `CMap`, `rlight == 0` means unseen / out-of-LOS.
- **`DIST = 60` (`121×121` grid) is synchronized between server and client** (`Astonia_3_Server/{client.h,server.h,los.h}` and `net::server_map::DIST` on the client). `game::display_list::make_quick` iterates the **Manhattan diamond** `|mx - DIST| + |my - DIST| <= DIST`, not the full square.
- **Zoom & mouse picking:** Default and reset zoom is `0.75×` (`0.75×`–`2.0×`). `hd_unproject_world` must stay the exact inverse of `renderer::scene::map_lx`/`map_ly` (`py = 270.0 - VIEW.y_offset as f32 * 0.5`), and `gui/pick.rs` functions (`get_near_ground`, `get_near_item`, `get_near_char`) must use their `(x, y)` args, not raw `INPUT.mousex/y`.
- **Frame pacing:** Keep `LOOP_STATE.next_render_ms` continuous across server ticks in `gui/event_loop.rs`; `GameLoop::step()` returns the next wake `Instant` for `winit`'s `ControlFlow::WaitUntil`.
- **Cross-platform parity:** Clipboard paste uses `arboard` via `platform::read_clipboard_text()`, and client unique-ID persistence uses `unique.dat` on all platforms (`windows-sys` and `raw-window-handle` are no longer direct dependencies). Keep any platform-specific `extern "system"` hooks (such as `app.rs` timer resolution/crash filter) strictly behind `#[cfg(windows)]`.
- **`.gitignore`:** `/game/` is anchored to the repo root so `Astonia_3_Client/render_rs/src/game/mod.rs` remains tracked.

## Git Workflow

- Commit and push directly to `main` in clean, logical chunks.
- Run `git add`, `git commit`, and `git push` as separate unchained commands.
