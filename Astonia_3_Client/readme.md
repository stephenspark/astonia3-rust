# Astonia 3 Client (`render_rs`)

Pure Rust 64-bit cross-platform client (`Astonia3(.exe)` / `moac(.exe)`) with **`winit 0.30`**, **`fontdue`**, a **`wgpu` (Vulkan/DX12/Metal) HDR shader renderer**, and a **`cpal` audio engine** — zero C runtime files, zero SDL2, zero CMake/Ninja.

## Layout

- `render_rs/src/` — Pure Rust client source:
  - `display/` — sprite/image cache, color blending, bitmap text/chat buffer, viewport/fullscreen handling
  - `gui/` — actions, commands, platform-agnostic event loop (`GameLoop`), frame draw/perf, HUD, layout, math, panels, picking, popups, state
  - `game/` — display list, help overlay, minimap/map, scene builder, speech bubbles/nameplates
  - `net/` — TCP/zlib connection, client protocol builders, server packet handlers
  - `renderer/` — `wgpu` HDR pipeline, scene, modern UI, WGSL tests
  - `sprite/` — animated/world & character sprite transforms
  - Core modules: `app.rs`, `atlas.rs`, `audio.rs`, `autotest.rs`, `font.rs`, `font_data.rs`, `log.rs`, `login.rs`, `particles.rs`, `platform.rs`, `questlog.rs`, `skill.rs`, `sprite_loader.rs`, `upscale.rs`, `util.rs`, `shaders.wgsl`
- `moac/` — Runtime binary (`moac.exe`), Windows resources (`resource.rc` / `resource.h`), `res/`, `sound.pak`, and standalone helper tools (`pak_tool.c`).

## Build & Test

From the repository root (requires Rust `cargo`, plus Visual Studio Build Tools on Windows for `rc.exe`/linking):

```powershell
cargo xtask build     # Build release Astonia3(.exe) and moac(.exe)
cargo xtask test      # Run unit tests (--release --lib -- --test-threads=1)
cargo xtask qa [png]  # Run silent headless QA check as QATest
```

## Run

From the repository root:
- **`Astonia3.exe`** (or `cargo xtask play`) — launches in Dynamic Native mode (resizable, borderless fullscreen via `F11`).

Default server IP is `127.0.0.1` (`render_rs/src/net/mod.rs`).

## Custom Art & Audio Overrides

- **Custom Sprites**: Drop 32-bit RGBA PNGs into `Astonia_3_Client/gfx_hd/<bucket>/<sprite_id>.png` to override any sprite (raw reference PNGs remain in `Astonia_3_Client/gfx_raw/` if extracted).
- **HD SFX**: Drop 16-bit WAV overrides in `Astonia_3_Client/sfx_hd/%03d.wav`.
- **Ambient Music**: Drop looping WAVs in `Astonia_3_Client/music/area_<id>.wav` or `default.wav`.

See the [root README](../README.md) for the full hotkey table (`F5`–`F12`, `Ctrl+Wheel` zoom) and shader details.
