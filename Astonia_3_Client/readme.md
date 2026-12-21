# Astonia 3 Client (`render_rs`)

Pure Rust 64-bit Windows client (`moac.exe`) with a **`wgpu` (Vulkan/DX12) HDR shader renderer** and **`cpal` WASAPI audio engine**—zero C runtime files, zero SDL2, zero CMake/Ninja.

## Layout

- `render_rs/src/` — Pure Rust client source:
  - `display/` — sprite/image cache, color blending, bitmap text/chat buffer, Win32 windowing
  - `gui/` — actions, commands, event loop, frame draw/perf, HUD, layout, math, panels, picking, popups, state
  - `game/` — display list, help overlay, minimap/map, scene builder, speech bubbles/nameplates
  - `net/` — TCP/zlib connection, client protocol builders, server packet handlers
  - `renderer/` — `wgpu` HDR pipeline, scene, modern UI, WGSL tests
  - `sprite/` — animated/world & character sprite transforms
  - Core modules: `app.rs`, `atlas.rs`, `audio.rs`, `font.rs`, `font_data.rs`, `log.rs`, `login.rs`, `particles.rs`, `questlog.rs`, `skill.rs`, `sprite_loader.rs`, `upscale.rs`, `util.rs`, `shaders.wgsl`
- `moac/` — Runtime binary (`moac.exe`), Windows resources (`resource.rc` / `resource.h`), `res/`, `sound.pak`, and standalone helper tools (`pak_tool.c`).

## Build & Test

From the repository root (requires Visual Studio 2019+ Build Tools for `rc.exe`/linking and Rust `cargo`):

```powershell
.\build_client.bat   # Build release moac.exe and copy to Astonia_3_Client\moac\moac.exe
.\test_client.bat    # Run unit tests (--release --lib -- --test-threads=1)
```

## Run

From the repository root:
- `play.bat` — launches `moac.exe -w -s` in Dynamic Native mode (resizable, borderless fullscreen via `F11`).

Default server IP is `127.0.0.1` (`render_rs/src/net/mod.rs`).

## Custom Art & Audio Overrides

- **Custom Sprites**: Drop 32-bit RGBA PNGs into `Astonia_3_Client/gfx_hd/<bucket>/<sprite_id>.png` to override any sprite (raw reference PNGs remain in `Astonia_3_Client/gfx_raw/` if extracted).
- **HD SFX**: Drop 16-bit WAV overrides in `Astonia_3_Client/sfx_hd/%03d.wav`.
- **Ambient Music**: Drop looping WAVs in `Astonia_3_Client/music/area_<id>.wav` or `default.wav`.

See the [root README](../README.md) for the full hotkey table (`F5`–`F12`, `Ctrl+Wheel` zoom) and shader details.
