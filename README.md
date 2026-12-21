# Astonia 3 Rust

A pure-Rust 64-bit `wgpu` HD remaster client for **Astonia 3** paired with a Dockerized server stack (MariaDB 10.11) — zero C runtime files, zero SDL2, zero CMake, zero `.bat`/`.sh` wrapper scripts. Uses cross-platform **`winit 0.30`**, **`fontdue`**, and **`cpal`** audio. Includes an illustrated dark-fantasy ARPG HUD (flanking HP/MP globes, carved-stone/gold-filigree frames, matching login screen), dynamic ultrawide viewport, expanded `DIST=60` (`121×121`) live view range, and solo AI companions.

![Astonia 3 Modded — Rust wgpu Remaster & Modern Forged-Iron HUD](docs/screenshot_remaster.jpg)
*21:9 Dynamic Native viewport in Cameron at dusk — Vulkan HDR lighting, 2.5D ray-traced shadows, floating GPU particles, live radar minimap, and the forged-iron & brass Modern HUD.*

> For the original upstream project, see [eddoww/astonia3](https://github.com/eddoww/astonia3). Quick references also live in [Astonia_3_Server/readme.md](Astonia_3_Server/readme.md) and [Astonia_3_Client/readme.md](Astonia_3_Client/readme.md).

---

## What's Changed in This Fork

### Docker & Modern Build Fixes
- **Native 64-bit one-command Docker stack** ([Dockerfile](Dockerfile), [docker-compose.yml](docker-compose.yml)): multi-stage native 64-bit Debian Bookworm build compiling the server, `chatserver`, `update_server`, account/character tools, and all zone `.dll` modules alongside **MariaDB 10.11** (no 32-bit emulation required, while preserving 100% binary compatibility with 32-bit `merc.sql` / `storage.sql` / existing player saves via [disk32.h](Astonia_3_Server/disk32.h)).
- **Self-healing process supervision** ([docker/entrypoint.sh](docker/entrypoint.sh)): supervises `chatserver`, `update_server`, and every area process with automatic crash restart + exponential backoff and clean `SIGTERM` propagation on shutdown.
- **Crash-safe InnoDB database & automatic seeding** ([docker/init-db.sh](docker/init-db.sh), [docker/entrypoint.sh](docker/entrypoint.sh)): converts legacy MySQL 3.23 `TYPE=MyISAM` tables to **ACID crash-safe `ENGINE=InnoDB ROW_FORMAT=DYNAMIC`** (with a 256 MB InnoDB buffer pool, `innodb_flush_log_at_trx_commit=1`, and automatic startup migration for existing `db_data` volumes) and imports `create_tables.sql`, `storage.sql`, and `merc.sql` on first boot.
- **Env-configurable networking**: `MYSQL_HOST`, `MYSQL_PASSWORD`, and `SERVER_IP` replace hardcoded IPs/hosts (`storage.astonia.com`, `212.202.240.67`).
- **Modern GCC, 64-bit & MariaDB fixes**: portable `clock_gettime` in [rdtsc.c](Astonia_3_Server/rdtsc.c), 64-bit pointer-safe `notify`/`char_driver` signatures, fixed 32-bit `long`/`time_t` casts, standard `malloc`-backed [mem.c](Astonia_3_Server/mem.c), `-fcommon`, fixed `update_server` `-lm` link order, and fixed `mysql_init()` before `mysql_real_connect()` on DB reconnects.

### Gameplay Mods (Solo / Fast-Progression Friendly)
All core multipliers are **env-var configurable at runtime** (defaults in [Astonia_3_Server/tool.h](Astonia_3_Server/tool.h) and [docker-compose.yml](docker-compose.yml), no Docker rebuild needed to tune):
- **x100 XP gain** (`EXP_MULTIPLIER=100`, with 64-bit overflow clamping)
- **x50 Gold drops & quest/mission rewards** (`GOLD_MULTIPLIER=50`, excluding player corpses and club withdrawals)
- **x50 Military points** (`MILITARY_MULTIPLIER=50`, with max-rank clamp fix)
- **Uncapped skills** (`SKILL_MAX=500`, removing the 50 pre-Arch / 100 Seyan / 115 Arch walls)
- **Boosted player movement/action speed** (`PLAYER_SPEED_BONUS=360`, ~1.8×–2× faster for players only)
- **Auto-VIP (`AUTO_VIP=1`)** granted on login so Arch-Mage/Gatekeeper trials, Orbs, multi-professions, and Random Dungeon shrines are unlocked out of the box
- **Solo AI Companion / Mercenary (`/companion`)** ([Astonia_3_Server/companion.c](Astonia_3_Server/companion.c)): summon a level-scaled **Companion Knight** (`/companion warrior` — tanks with Warcry & two-handed melee) or **Companion Mage** (`/companion mage` — auto-Heals & Blesses you, casts Magic Shield, Fireball, Lightning & Freeze), switch stances (`/companion aggressive | defensive | passive | dismiss`), credits all kills/XP/loot to you, and automatically follows you across zone teleporters via persistent character PPD.
- **Macro Daemon disabled** ([Astonia_3_Server/base.c](Astonia_3_Server/base.c))

### Modern 64-Bit Pure Rust Client (`wgpu` HD Remaster)
- **Borland C++ 5.5, CMake, Ninja, SDL2 & `.bat`/`.sh` wrappers retired**: the entire client (`Astonia3.exe` / `moac.exe`) is **pure Rust** with zero C runtime source files, built and tested via idiomatic cross-platform **`cargo xtask`** ([xtask/](xtask/), [.cargo/config.toml](.cargo/config.toml)).
- **Clean modular Rust architecture** (`Astonia_3_Client/render_rs/src/`): organized into `display/` (cache, color, bitmap text/chat buffer, viewport/fullscreen), `gui/` (actions, commands, event loop, frame, HUD, layout, math, panels, picking, popups, state), `game/` (display list, help, map, scene builder, overlays), `net/` (TCP/zlib, protocol, server packet handlers), `renderer/` (`wgpu` HDR pipeline, scene, UI, tests), `sprite/` (world/character sprite transforms), and `platform.rs` (`winit 0.30` window/input bridge).
- **Cross-platform `winit 0.30` + `fontdue` typography**: portable windowing, input, borderless fullscreen, and antialiased serif/sans TrueType font atlases rasterized via `fontdue` (loading system TTFs on Windows/Linux/macOS with optional `res/ui_*.ttf` overrides) — zero Win32 GDI or Win32 windowing dependency.
- **Expanded live view range (`DIST=60`, `121×121` grid)**: synchronized between server (`Astonia_3_Server/{client.h,server.h,los.h}`) and client (`net::server_map::DIST`) so zoomed-out widescreen viewports (`0.75×` default) fill cleanly edge-to-edge with no black seams or fog-cache artifacts.
- **Rust `wgpu` + WGSL HDR Shader Engine** ([Astonia_3_Client/render_rs/src/renderer/](Astonia_3_Client/render_rs/src/renderer/), [Astonia_3_Client/render_rs/src/shaders.wgsl](Astonia_3_Client/render_rs/src/shaders.wgsl), [Astonia_3_Client/render_rs/src/atlas.rs](Astonia_3_Client/render_rs/src/atlas.rs)): renders to a cross-platform `winit` surface over native **Vulkan / DirectX 12 / Metal** (`wgpu::Backends::PRIMARY`) with a 7-stage `Rgba16Float` HDR pipeline:
  - **2048×2048 GPU Dynamic Texture Atlas** (with 1px extruded edge gutters) + automatic `gfx_hd/` PNG overrides with native `wgpu` scaling.
  - **2.5D GPU Ray-Traced Shadows, Multi-Bounce Path-Traced GI & Auto-Normal Maps**: 146×146 ping-pong HDR path-traced GI + RT-AO, up to **64 dynamic colored point lights** with 14-step tile-space shadow rays, **24-hour rotating directional sun & moon shadows + time-of-day grading**, and **live Sobel 2.5D tangent-space normals + specular highlights**.
  - **Planar Water Reflections, Volumetric Ground Fog & GPU Compute Particles** ([particles.rs](Astonia_3_Client/render_rs/src/particles.rs)): real-time mirrored/rippled water reflections, world-anchored FBM volumetric mist with sun/torch light shafts, and a **4,096-slot `@compute` particle & roof-aware weather engine** (rain with splash rings, snow, volcanic ash, and wall-bouncing spell sparks).
  - **HDR Procedural VFX, Screen-Space Distortion & Combat Feedback**: branching HDR GPU lightning bolts, glowing magic pulse rings, expanding blast shockwaves & lava/fireball heat-haze refraction, micro camera shake, low-HP crimson pulse & freeze frost vignettes, and shader rim-outlines on hovered targets/loot/objects.
  - **4-Level Dual-Kawase HDR Bloom, Tilt-Shift HD-2D DoF & True HDR10 Output**: multi-mip Dual-Kawase bloom pyramid + **AMD FidelityFX CAS** sharpening + toggleable **Tilt-Shift Depth of Field** diorama blur + optional **HDR10 / scRGB** swapchain output (`F5` cycles Full / CAS Only / Raw).
  - **Illustrated Dark-Fantasy ARPG HUD, Globes, Radar & Login Screen**: carved-obsidian, hammered wrought-iron, and antique-gold filigree UI suite embedded directly in the binary — flanking circular Ruby `HP` (with Magic Shield arc) and Sapphire `MP` globes, focused combat dock (`F1–F4` quickslots, `Walk`/`Fast`/`Sneak` stance, `Interact`, `EN` bar, `XP` hairline, hover tooltips), bottom-right `Bag`/`Skills`/`Menu` strip, clear `Day`/`Night` + `Gold` status header, compass-crowned `121×121` GPU radar minimap (`Ctrl+M`), matching Gothic login screen with chiseled **ASTONIA III** emblem, **Alt Highlight**, **Tab Target Cycling** + Target Frame, **Photo Mode (`Ctrl+P`)**, **Live WGSL Hot-Reload (`Ctrl+R`)**, and live **XP/hr & Gold/hr** pill.
  - **Hardware Camera Zoom** (`Ctrl + Mouse Wheel` `0.75×`–`2.0×`, `Ctrl + 0` reset) with zoom-aware world mouse picking while keeping the HUD crisp at 1:1.
- **Pure-Rust WASAPI Audio, 3D Ray-Traced Wall Occlusion & Spatial Reverb DSP** ([Astonia_3_Client/render_rs/src/audio.rs](Astonia_3_Client/render_rs/src/audio.rs)): 32-voice stereo `cpal` WASAPI mixer with **acoustic ray-tracing through the live wall grid** (muffling distant sounds behind stone walls via per-voice low-pass filtering), pure-Rust **Schroeder stereo reverb**, built-in procedural dark-fantasy ambient score, `sfx_hd/%03d.wav` overrides, `sound.pak` fallback, and smoothly crossfaded per-area looping music (`music/area_<id>.wav` → `music/default.wav`).
- **Custom Asset Extraction & Override Pipeline** ([Astonia_3_Client/moac/pak_tool.c](Astonia_3_Client/moac/pak_tool.c)): extracts all 49,401 sprites from `gfx/*.pak` and all 50 SFX from `sound.pak` as reference templates; drop replacement RGBA PNGs into `Astonia_3_Client/gfx_hd/` to override any sprite individually.
- **High-Refresh Frame Pacing & Low-Latency Networking**: monotonic `std::time::Instant` sub-tick interpolation driven by `winit` `ControlFlow::WaitUntil` automatically matches native monitor refresh rates up to 360 Hz (replacing the legacy 15.6 ms `GetTickCount()` 64 FPS cap), paired with `TCP_NODELAY` on client/server sockets, removed 500 ms dial-up jitter buffer (0–1 ticks / ~41 ms), `timeBeginPeriod(1)` on Windows, and no unfocused Alt-Tab throttle.
- Pre-configured to connect to `127.0.0.1` in developer (`NO_UPDATE`) mode.

---

## Quick Start: Running the Server (Docker)

### Prerequisites
- Docker Desktop (or Docker Engine with Compose v2)

### 1. Build & start the server + database
```bash
docker compose up -d --build
```

This initializes MariaDB (`merc` database), starts `chatserver` (`5554`), `update_server` (`6214`), and all **34 playable areas** (`5556–5589`).

Check startup logs:
```bash
docker compose logs -f server
```

Stop cleanly (sends `SIGTERM` so all players save before exit):
```bash
docker compose down
```

### 2. Create an account & character
A default admin character (**`Ishtar`** / **`rene754`**) is pre-seeded from `merc.sql`, or you can create your own inside the running container:

```bash
docker compose exec server ./create_account
docker compose exec server ./create_character
```

### 3. Configuration & Tuning
Override defaults in `docker-compose.yml` or a `.env` file (restart the `server` container to apply — no rebuild needed):
- `SERVER_IP` (default `127.0.0.1`) — set to your LAN or public IP if remote players are connecting.
- `AREAS` — space-separated list of area IDs to boot (defaults to all 34 playable areas).
- `MYSQL_PASSWORD` (default `flni1sbu`).
- `ENABLE_UPDATE_SERVER` (default `1`).
- `EXP_MULTIPLIER` (default `100`), `GOLD_MULTIPLIER` (default `50`), `MILITARY_MULTIPLIER` (default `50`), `SKILL_MAX` (default `500`), `PLAYER_SPEED_BONUS` (default `360`), `AUTO_VIP` (default `1`).

---

## Quick Start: Building & Running the Client

1. **Prerequisites**: **Rust (`cargo` / `rustc`)**, plus Visual Studio Build Tools (`rc.exe`) on Windows (auto-located by `cargo xtask`).
2. **Build**:
   ```powershell
   cargo xtask build
   ```
   Compiles release mode and places self-locating **`Astonia3.exe`** at the repo root (and `Astonia_3_Client\moac\moac.exe`).
3. **Run unit tests**:
   ```powershell
   cargo xtask test
   ```
4. **Play**:
   - Double-click **`Astonia3.exe`** (or run `cargo xtask play`) — opens in **Dynamic Native** mode scaled to your monitor's aspect ratio (16:9, 21:9, 32:9, etc.) and dynamically expands on resize or fullscreen (`F11`).
5. **Headless QA verification**:
   ```powershell
   cargo xtask qa [path/to/shot.png]
   ```
   Runs completely hidden and silent as the dedicated `QATest` account.

### In-Game Remaster Hotkeys
| Key | Action |
|---|---|
| `F5` | Cycle Shader Post-FX (`Full: HDR Bloom + CAS + Vignette` → `CAS Only` → `OFF`) |
| `F6` | Toggle 120+ FPS / native-refresh sub-tick interpolation (ON/OFF) |
| `F7` | Toggle live FPS, GPU backend & zoom pill |
| `F8` | Toggle TrueType vs classic bitmap fonts |
| `F9` | Toggle Viewport Mode (`Dynamic Native (expands on resize)` ↔ `Classic 4:3 (800×600)`) |
| `F10` | Toggle custom `gfx_hd/` sprite overrides (live A/B comparison) |
| `F11` / `Alt+Enter` | Toggle borderless fullscreen |
| `F12` | Toggle 3-tab frosted-glass Remaster, VFX & Debug Tuning panel |
| `Ctrl + M` | Toggle live GPU Corner Radar Minimap |
| `Ctrl + P` | Toggle Photo Mode (hides HUD + enables cinematic Tilt-Shift DoF) |
| `Ctrl + H` | Toggle **Modern Forged-Iron ARPG HUD** (default ON) vs Classic `800×600` HUD |
| `Ctrl + I` / `Ctrl + K` | Toggle collapsible **Inventory & Gear** / **Skills** frosted drawers (in Modern HUD) |
| `Hold Alt` | **Highlight All Nearby**: HDR rim-outlines & floating pills on Loot (gold), Doors/Chests (emerald), NPCs/Companions (cyan), Enemies (crimson) |
| `Tab` / `Shift+Tab` | Cycle & lock nearby targets/interactables (pulsing target ring + Top-Center Target Frame) |
| `Ctrl + E` / `Ctrl + Space` | **Smart Interact**: loot nearby item, open/use door/chest/shrine, attack locked enemy, or greet NPC (also bare `E` / `Space` when **Action Keys** is toggled ON in `F12`) |
| `Ctrl + R` | Live hot-reload `shaders.wgsl` from disk without restarting |
| `Ctrl + Mouse Wheel` | Hardware camera zoom (`0.75×`–`2.0×`) |
| `Ctrl + 0` | Reset camera zoom to `0.75×` |
| `Ctrl + =` / `Ctrl + -` | Increase / decrease SFX volume |
| `Ctrl + ]` / `Ctrl + [` | Increase / decrease Music volume |
| `Mouse Wheel` (over chat) | Scroll chat log up / down |

### Custom Asset Override Folders
- **Custom Sprites**: `Astonia_3_Client/gfx_hd/<bucket>/<sprite_id>.png` (32-bit RGBA PNG at native, 2×, or 4× resolution; bucket = `floor(sprite_id / 1000)`)
- **HD Sound Effects**: `Astonia_3_Client/sfx_hd/%03d.wav` (e.g. `001.wav`..`050.wav`; run `pak_tool.exe extract-sfx Astonia_3_Client\moac\sound.pak Astonia_3_Client\sfx_raw` to inspect originals)
- **Ambient Area Music**: `Astonia_3_Client/music/area_<id>.wav` (falls back to `Astonia_3_Client/music/default.wav`)

---

## Credits & License

This project is based on the **Astonia 3** engine by **Daniel Brockhaus** ([brockhaus.org](https://brockhaus.org)), forked from [eddoww/astonia3](https://github.com/eddoww/astonia3) by **Edwin de Jong**.

> The software is provided "as is" without warranty of any kind.
>
> You are free to use it as you see fit, as long as you give proper credit. That is, add: "is based on the Astonia 3 engine by Daniel Brockhaus" and a link to brockhaus.org to your game or your website.
>
> If you make money with it, I ask that you donate 10% of the revenue to a charity of your choice.
>
> If you make more than US$100.000 (one-hundred-thousand US dollars) a year with Astonia, then please contact Daniel at `daniel at brockhaus dot org` to discuss a commercial license.
