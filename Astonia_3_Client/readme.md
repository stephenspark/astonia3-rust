# Astonia 3 Client (`astonia_client`)

Pure Rust 64-bit cross-platform client (`Astonia3(.exe)` / `moac(.exe)`) with **`winit 0.30`**, **`fontdue`**, a **`wgpu` (Vulkan/DX12/Metal) HDR shader renderer**, and a **`cpal` audio engine** — zero C runtime files, zero SDL2, zero CMake/Ninja.

## Layout

- `../astonia_client/src/` — Pure Rust client source:
  - `display/` — sprite/image cache, color blending, bitmap text/chat buffer, viewport/fullscreen handling
  - `gui/` — actions, commands, platform-agnostic event loop (`GameLoop`), frame draw/perf, HUD, layout, math, panels, picking, popups, state, silent FIFO item hover tooltips (`tooltip.rs`)
  - `game/` — display list, help overlay, minimap/map, scene builder, speech bubbles/nameplates
  - `net/` — TCP/zlib connection, client protocol builders, server packet handlers
  - `renderer/` — `wgpu` HDR pipeline, scene, painted dark-fantasy UI (`ui/{mod,companion,drawers,f12,frame,hud,login,widgets}.rs`), WGSL tests
  - `sprite/` — animated/world & character sprite transforms
  - Core modules: `app.rs`, `atlas.rs`, `audio.rs`, `autotest.rs`, `font.rs`, `font_data.rs`, `log.rs`, `login.rs`, `particles.rs`, `platform.rs`, `questlog.rs`, `skill.rs`, `sprite_loader.rs`, `upscale.rs`, `util.rs`, `shaders.wgsl`
- `gfx_hd/` — **687** tracked HD PNG sprite replacements (100% `IF_TAKE` inventory icons + environment Passes 1 & 2).
- `moac/` — Runtime binary (`moac.exe`), Windows resources (`resource.rc` / `resource.h`), 24 painted UI assets in `res/`, and `sound.pak`.

## Build & Test

From the repository root (requires Rust `cargo`, plus Visual Studio Build Tools on Windows for `rc.exe`/linking):

```powershell
cargo xtask build     # Build release Astonia3(.exe) and moac(.exe)
cargo xtask test      # Run 66 client unit tests (dev profile by default, --test-threads=1; pass --release for release)
cargo xtask verify    # Run fmt --check, lint, server tests, and client tests
cargo xtask qa [png]  # Run silent headless QA check as QATest
```

## Run

From the repository root:
- **`Astonia3.exe`** (or `cargo xtask play`) — launches in Dynamic Native mode (resizable, borderless fullscreen via `F11`).
- Pass **`-server <host:port>`** to override the realm address (e.g. `-server 127.0.0.1:5557` for a second `astonia_server` instance).

Default server address is `127.0.0.1:5556` (`astonia_client/src/app.rs`).

## Custom Art & Audio Overrides

- **Custom Sprites**: Drop 32-bit RGBA PNGs into `Astonia_3_Client/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`). Note: check `astonia_client/src/sprite/anim.rs` before replacing `59xxx` map IDs, as many alias onto `12xxx`/`14xxx`/`20xxx` base sprites.
- **HD SFX**: Drop 16-bit WAV overrides in `Astonia_3_Client/sfx_hd/%03d.wav`.
- **Ambient Music**: Drop looping WAVs in `Astonia_3_Client/music/area_<id>.wav` or `default.wav`.

See the [root README](../README.md) for the full hotkey table (`F5`–`F12`, `Ctrl+Wheel` zoom, `4. World Rates`), server options, and shader details.
