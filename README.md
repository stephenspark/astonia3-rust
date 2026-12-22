# Astonia 3 Rust

A pure-Rust 64-bit **`wgpu`** HD remaster client for **Astonia 3** paired with a Dockerized server stack (MariaDB 10.11). Built with **`winit 0.30`**, **`fontdue`**, **`cpal`**, and idiomatic **`cargo xtask`** tooling — zero C runtime files, zero SDL2, zero CMake.

![Astonia 3 Rust — In-Game Remaster & Modern Dark-Fantasy HUD](docs/screenshot_remaster.jpg)
*Dynamic Native 21:9 viewport in Cameron at dawn — Vulkan HDR lighting, 2.5D ray-traced shadows, `DIST=60` view range, refractive crystal HP/MP globes, 9-slice forged-iron HUD, and `121×121` live radar.*

![Astonia 3 Rust — Twilight Citadel Login Screen](docs/screenshot_login.jpg)

---

## Highlights

- **Pure-Rust Cross-Platform Client** (`Astonia_3_Client/render_rs/`): native **Vulkan / DirectX 12 / Metal** via `wgpu`, `winit 0.30` windowing/input, `fontdue` TrueType typography, `cargo xtask` builds, and headless QA tooling.
- **HDR Rendering Pipeline** (`src/shaders.wgsl`): 2.5D tile-space ray-traced shadows, path-traced GI, 64 dynamic lights, planar water reflections, volumetric ground fog, 4,096-slot GPU compute particles & weather, Dual-Kawase bloom, AMD CAS sharpening, Tilt-Shift DoF, live WGSL hot-reload (`Ctrl+R`), and `0.75×–2.0×` camera zoom.
- **Modern Dark-Fantasy ARPG UI**: 9-slice forged-iron & gold-filigree frames, **refractive crystal HP & MP glass globes** (Snell's-law refraction, caustics, sloshing meniscus), obsidian `ALT | Spells` / `CTRL | Target` / `SHIFT | Items` hotkey ribbon, borderless world nameplates, `Tab` targeting, and matching gothic login screen.
- **Spatial Audio & Music** (`src/audio.rs`): 32-voice `cpal` mixer with acoustic wall occlusion, Schroeder stereo reverb, procedural crossfading chamber-string & Karplus-Strong harp score, and custom WAV overrides.
- **Smooth High-Refresh Netcode**: exact `24 Hz` drift-corrected sub-tick interpolation matched to your monitor's refresh rate (up to 360 Hz) with `TCP_NODELAY` and expanded `DIST=60` (`121×121`) server/client view range.
- **One-Command Docker Server** (`docker-compose.yml`): native 64-bit Debian Bookworm build of all 34 playable areas, `chatserver`, `update_server`, self-healing supervision, crash-safe InnoDB MariaDB 10.11, and solo-friendly defaults (`x100` XP, `x50` Gold, `x50` Military, `SKILL_MAX=500`, `AUTO_VIP=1`, `/companion` AI mercenary).

---

## Quick Start

### 1. Start the Server (Docker)
```bash
docker compose up -d --build
```
Starts MariaDB (`merc`), `chatserver` (`5554`), `update_server` (`6214`), and all 34 areas (`5556–5589`). A seeded admin character (**`Ishtar`** / **`rene754`**) is ready out of the box, or create a new one:
```bash
docker compose exec server ./create_account
docker compose exec server ./create_character
```
Stop cleanly (saves players before exit): `docker compose down` · Logs: `docker compose logs -f server`

### 2. Build & Play the Client
Requires **Rust** (plus VS Build Tools for `rc.exe` on Windows, auto-located by `xtask`):
```bash
cargo xtask build   # Builds release Astonia3(.exe) and moac(.exe)
cargo xtask test    # Runs unit tests (--test-threads=1)
cargo xtask play    # Launches the client against 127.0.0.1:5556
cargo xtask qa      # Headless silent verification as QATest
```

---

<details>
<summary><b>In-Game Hotkeys</b></summary>

| Key | Action |
|---|---|
| `Hold Alt` / `Ctrl` / `Shift` | Show `ALT \| Spells`, `CTRL \| Target`, or `SHIFT \| Items` ribbon (`Alt` also highlights nearby units & loot) |
| `Tab` / `Shift+Tab` | Cycle & lock nearby targets (ground ring + top-center Target Frame) |
| `Ctrl + E` / `Ctrl + Space` | Smart Interact: loot, use door/chest/shrine, attack target, or greet NPC (bare `E`/`Space` with Action Keys ON in `F12`) |
| `Ctrl + Mouse Wheel` / `Ctrl + 0` | Camera zoom (`0.75×`–`2.0×`) / reset to `0.75×` |
| `Ctrl + I` / `Ctrl + K` | Toggle Equipment & Bag / Character Skills drawers |
| `Ctrl + M` / `Ctrl + H` / `Ctrl + P` | Toggle Radar Minimap / Modern vs. Classic HUD / Photo Mode |
| `F5` – `F8` | Cycle Post-FX / toggle interpolation / FPS pill / TTF vs. bitmap fonts |
| `F9` / `F10` / `F11` / `F12` | Toggle viewport mode / `gfx_hd/` sprites / fullscreen / Remaster Settings |
| `Ctrl + R` | Hot-reload `shaders.wgsl` from disk |
| `Ctrl + =` / `-` · `Ctrl + ]` / `[` | Adjust SFX / Music volume |

</details>

<details>
<summary><b>Server Tuning & Custom Asset Overrides</b></summary>

**Server env vars** (set in `docker-compose.yml` or `.env`, restart `server` container):
- Networking: `SERVER_IP` (`127.0.0.1`), `MYSQL_PASSWORD` (`flni1sbu`), `AREAS`, `ENABLE_UPDATE_SERVER` (`1`)
- Gameplay: `EXP_MULTIPLIER` (`100`), `GOLD_MULTIPLIER` (`50`), `MILITARY_MULTIPLIER` (`50`), `SKILL_MAX` (`500`), `PLAYER_SPEED_BONUS` (`360`), `AUTO_VIP` (`1`), `NO_FOG_OF_WAR` (`1`)
- AI Companion commands: `/companion warrior`, `/companion mage`, `/companion aggressive | defensive | passive | dismiss`

**Client overrides:**
- Sprites: `Astonia_3_Client/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`)
- Sound effects: `Astonia_3_Client/sfx_hd/%03d.wav`
- Music loops: `Astonia_3_Client/music/area_<id>.wav` (falls back to `music/default.wav`)

</details>

<details>
<summary><b>Repository Layout</b></summary>

- `Astonia_3_Client/render_rs/` — Pure-Rust client (`display/`, `gui/`, `game/`, `net/`, `renderer/`, `sprite/`, `shaders.wgsl`)
- `Astonia_3_Client/moac/` — Embedded UI/icon assets, `sound.pak`, and `pak_tool.c`
- `Astonia_3_Server/` — Legacy C server built in Docker (`companion.c`, `disk32.h`, zone modules)
- `xtask/` — Cross-platform build/test/play/qa runner
- More notes: [Astonia_3_Client/readme.md](Astonia_3_Client/readme.md) · [Astonia_3_Server/readme.md](Astonia_3_Server/readme.md)

</details>

---

## Credits & License

Based on the **Astonia 3** engine by **Daniel Brockhaus** ([brockhaus.org](https://brockhaus.org)), originally forked from [eddoww/astonia3](https://github.com/eddoww/astonia3) by **Edwin de Jong**.

> The software is provided "as is" without warranty of any kind.
>
> You are free to use it as you see fit, as long as you give proper credit ("is based on the Astonia 3 engine by Daniel Brockhaus" with a link to brockhaus.org).
>
> If you make money with it, Daniel asks that you donate 10% of the revenue to a charity of your choice. Above US$100,000/year, contact `daniel at brockhaus dot org` for a commercial license.
