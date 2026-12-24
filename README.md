# Astonia 3 Rust

A pure-Rust 64-bit **`wgpu`** HD remaster client and **SQLite/TOML** game server for **Astonia 3**. Built with **`winit 0.30`**, **`fontdue`**, **`cpal`**, **`rusqlite`**, and **`cargo xtask`** tooling — zero C runtime files, zero MariaDB, zero SDL2, zero CMake.

![Astonia 3 Rust — In-Game Remaster & Modern Dark-Fantasy HUD](docs/screenshot_remaster.jpg)
*Dynamic Native viewport in the starting courtyard — Vulkan HDR lighting, 2.5D shadows, `DIST=60` view range, Pass 1 & 2 HD environment art (3×3 seamless flagstones, 3×3 sapphire arcane pad, oak ramparts, chests, barrels, carts, and trees), TrueType modern HUD, refractive crystal HP/MP globes, companion bar, and `121×121` live radar at 165 FPS.*

![Astonia 3 Rust — Twilight Citadel Login Screen](docs/screenshot_login.jpg)

---

## Highlights

- **Pure-Rust Cross-Platform Client** (`astonia_client/`): native **Vulkan / DirectX 12 / Metal** via `wgpu`, `winit 0.30` windowing/input, `fontdue` TrueType typography across every drawer & popup, `cargo xtask` builds, and headless QA tooling.
- **HDR Rendering Pipeline** (`astonia_client/src/shaders.wgsl`): 2.5D tile-space ray-traced shadows, path-traced GI, 64 dynamic lights, planar water reflections, volumetric ground fog, 4,096-slot GPU compute particles & weather, Dual-Kawase bloom, AMD CAS sharpening, Tilt-Shift DoF, live WGSL hot-reload (`Ctrl+R`), and `0.75×–2.0×` camera zoom.
- **Modern Dark-Fantasy ARPG UI**:
  - Painted UI suite (`25` PNG assets in `assets/ui/`) including 9-slice forged-iron & gold frames, gothic portrait niche, carved slot wells, dark cartography teleport map, and **refractive crystal HP & MP glass globes**.
  - **Silent FIFO item hover tooltips** on equipment, backpack, and container/shop items (zero chat spam; right-click still prints to chat).
  - Revamped paper-doll **Equipment & Bag** drawer, **Companion Party Frame**, bottom-up **WorldUnitPlate** bars, modernized **Color Toolbox / Tutor Hint / Teleport Network** popups, and **native Character Creation & Deletion** (`0xA3 0x01`).
  - **4-tab `F12` Settings** including **`4. World Rates`** for live tuning of server multipliers, speed bonus, skill cap, and Auto-VIP.
- **687 Curated HD Art Assets** (`assets/gfx_hd/`):
  - **100% `IF_TAKE` inventory icon coverage** across gear, consumables, quest items, and loot.
  - **Environment Passes 1 & 2:** lush meadow grass, dirt/gravel paths, **3×3 world-space seamless flagstones**, mossy woodland floor, **3×3 sapphire arcane teleporter circle**, stone pillars/curbs/arches, oak ramparts & ladders, blue knight chests, carts, crates, riveted barrels, oak & pine trees.
- **Spatial Audio & Music** (`astonia_client/src/audio.rs`): 32-voice `cpal` mixer with acoustic wall occlusion, Schroeder stereo reverb, procedural crossfading chamber-string & Karplus-Strong harp score, and custom WAV overrides.
- **Pure-Rust Server** (`astonia_proto/` + `astonia_server/`):
  - **Embedded SQLite** (WAL mode, zero Docker, zero MariaDB) behind a `Store` trait with automatic periodic rolling backups (`--backup-interval-mins`, `--backup-on-start`, `/backup`) and graceful `/shutdown`.
  - **Multi-zone 36-area world** (`ZoneManager` lazily loading `zone.toml` + zlib-compressed `A3MP` `tiles.bin.z` + `items.toml`/`chars.toml`, ~6.6 MB total), full combat/spells/caster AI/weapon skills, `IF_STEPACTION` floor triggers, wall switches, `driver=3` ball traps, **optional Bresenham LOS & dynamic world lighting** (`no_fog_of_war` toggle in `WorldRates`), **AI Companion**, **80-slot persistent Depot**, **Banking**, **Professions & Herbalism**, **Alchemy brewing & Orb/Metal enhancement**, **World Shrines**, **Military Ranks**, **Clans**, and **Offline Mail**.
  - **Declarative TOML quests** (`data/quests/*.toml` — Cameron, Aston, and 8 world regions, 21 quests total), hot-reloadable in-game via `/reloadquests`.
  - **World Rates defaults:** `exp_multiplier = 1`, `gold_multiplier = 1`, `military_multiplier = 1`, `player_speed_bonus = 0` (vanilla), keeping `skill_max = 500`, `auto_vip = true`, and `no_fog_of_war = true` (QoL defaults).
  - **Optional Docker image:** standalone **85.6 MB** container (`Dockerfile`) with quests and all 36 zones baked in.

---

## Quick Start

### 1. Build & Play the Client
Requires **Rust** (plus VS Build Tools for `rc.exe` on Windows, auto-located by `xtask`):
```powershell
cargo xtask build                     # Builds release Astonia3(.exe) in repo root
cargo xtask test                      # Runs 66 client unit tests
cargo xtask verify                    # Runs fmt --check, lint, test-server, and test
cargo xtask play                      # Launches the client against 127.0.0.1:5556
cargo xtask play -server host:port    # Connect to a custom server/port (e.g. 127.0.0.1:5557)
cargo xtask qa [shot.png]             # Headless silent verification as QATest
```

### 2. Run the Server (SQLite, No Docker — Default Port 5556)
```powershell
cargo xtask test-server               # Runs astonia_proto (7) + astonia_server (30) tests
cargo xtask server-rs                 # Runs on 5556 (or pass --port 5557, --backup-on-start)
cargo xtask server                    # Optional: runs pure-Rust server in Docker (or: docker compose up -d --build)
```
Creates `astonia.db` automatically, loads `data/zones/1/zone.toml` (+ `tiles.bin.z`, and other zones lazily) and `data/quests/*.toml`, and seeds `QATest`/`qatest` and `QAMage`/`qamage`.

---

<details>
<summary><b>In-Game Hotkeys</b></summary>

| Key | Action |
|---|---|
| `Hover Item` | Silent obsidian item tooltip (tier-tinted title, modifiers, requirements, auto-flip); right-click still prints to chat |
| `Hold Alt` / `Ctrl` / `Shift` | Show `ALT \| Spells`, `CTRL \| Target`, or `SHIFT \| Items` ribbon (`Alt` also highlights nearby units & loot) |
| `Tab` / `Shift+Tab` | Cycle & lock nearby targets (ground ring + top-center Target Frame) |
| `Ctrl + E` / `Ctrl + Space` | Smart Interact: loot, use door/chest/shrine, attack target, or greet NPC (bare `E`/`Space` with Action Keys ON in `F12`) |
| `Ctrl + Mouse Wheel` / `Ctrl + 0` | Camera zoom (`0.75×`–`2.0×`) / reset to `0.75×` |
| `Ctrl + I` / `Ctrl + K` | Toggle Equipment & Bag / Character Skills drawers |
| `Ctrl + M` / `Ctrl + H` / `Ctrl + P` | Toggle Radar Minimap / Modern vs. Classic HUD / Photo Mode |
| `F5` – `F8` | Cycle Post-FX / toggle interpolation / FPS pill / TTF vs. bitmap fonts |
| `F9` / `F10` / `F11` / `F12` | Toggle viewport mode / `gfx_hd/` sprites / fullscreen / Remaster & World Rates Settings |
| `Ctrl + R` | Hot-reload `shaders.wgsl` from disk |
| `Ctrl + =` / `-` · `Ctrl + ]` / `[` | Adjust SFX / Music volume |

</details>

<details>
<summary><b>Server Tuning, Quests & Custom Asset Overrides</b></summary>

**Pure-Rust server (`astonia_server`):**
- CLI flags: `--port <u16>` (`5556`), `--db <path>` (`astonia.db`), `--map <path>` (`data/zones/1/zone.toml`), `--zones <dir>`, `--quests <dir>` (`data/quests`), `--grant-admin <name>`, `--backup-interval-mins <u64>` (`60`), `--backup-on-start`
- Live commands (and `F12` → `4. World Rates`): `/rates`, `/rates set <exp|gold|military|speed|skill_max|auto_vip|fog|no_fog_of_war> <val>`, `/rates reset`, `/quests`, `/reloadquests`, `/teleport`, `/zone`, `/depot`, `/bank`, `/deposit`, `/withdraw`, `/companion`, `/prof`, `/enhance`, `/brew`, `/military`, `/clan`, `/mail`, `/tell`, `/shout`, `/ignore`, `/backup`, `/shutdown`, `/pos`, `/givexp <n>`, `/givegold <n>`
- AI Companion commands: `/companion warrior`, `/companion mage`, `/companion aggressive | defensive | passive | dismiss`
- Declarative content: `data/quests/*.toml` (`starter.toml`, `cameron.toml`, `aston.toml`, `world_regions.toml`) and `data/zones/<id>/{zone,items,chars}.toml` + `tiles.bin.z`

**Client overrides:**
- Sprites: `assets/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`)
- Sound effects: `assets/sfx_hd/%03d.wav`
- Music loops: `assets/music/area_<id>.wav` (falls back to `assets/music/default.wav`)

</details>

<details>
<summary><b>Repository Layout</b></summary>

- `astonia_proto/` — Shared wire-protocol constants, opcodes, password codec, and `WorldRates`
- `astonia_server/` — Pure-Rust server (`db.rs` SQLite, `world.rs`, `zones.rs`, `templates.rs`, `items.rs`, `companion.rs`, `quests.rs` TOML, `map.rs`, `wire.rs` TCP/zlib)
- `data/quests/` — Declarative TOML quest definitions (`starter.toml`, `cameron.toml`, `aston.toml`, `world_regions.toml` — 21 quests)
- `data/zones/` — 36 zones (`zone.toml` spawns, zlib-compressed `tiles.bin.z`, `items.toml`, `chars.toml`) + `generic/` templates
- `assets/` — Game client assets: `.pak` sprite packs (`gfx/`), 687 HD PNG overrides (`gfx_hd/`), 25 embedded UI/cursor/icon PNGs (`ui/`), and `sound.pak`
- `astonia_client/` — Pure-Rust client (`display/`, `gui/`, `game/`, `net/`, `renderer/`, `sprite/`, `res/`, `shaders.wgsl`)
- `xtask/` — Cross-platform build/check/fmt/lint/deny/test/verify/play/qa/server runner

</details>

---

## Credits & License

Based on the **Astonia 3** engine by **Daniel Brockhaus** ([brockhaus.org](https://brockhaus.org)), originally forked from [eddoww/astonia3](https://github.com/eddoww/astonia3) by **Edwin de Jong**.

> The software is provided "as is" without warranty of any kind.
>
> You are free to use it as you see fit, as long as you give proper credit ("is based on the Astonia 3 engine by Daniel Brockhaus" with a link to brockhaus.org).
>
> If you make money with it, Daniel asks that you donate 10% of the revenue to a charity of your choice. Above US$100,000/year, contact `daniel at brockhaus dot org` for a commercial license.
