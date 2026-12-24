# Astonia 3 Rust

A pure-Rust 64-bit **`wgpu`** HD remaster client for **Astonia 3**, with an active pure-Rust server rewrite (**`astonia_server`**, embedded **SQLite**, declarative **TOML** quests, zero Docker) alongside the legacy Dockerized C server (MariaDB 10.11). Built with **`winit 0.30`**, **`fontdue`**, **`cpal`**, and idiomatic **`cargo xtask`** tooling — zero C runtime files, zero SDL2, zero CMake.

![Astonia 3 Rust — In-Game Remaster & Modern Dark-Fantasy HUD](docs/screenshot_remaster.jpg)
*Dynamic Native viewport in the starting courtyard — Vulkan HDR lighting, 2.5D shadows, `DIST=60` view range, Pass 1 & 2 HD environment art (3×3 seamless flagstones, 3×3 sapphire arcane pad, oak ramparts, chests, barrels, carts, and trees), TrueType modern HUD, refractive crystal HP/MP globes, companion bar, and `121×121` live radar at 165 FPS.*

![Astonia 3 Rust — Twilight Citadel Login Screen](docs/screenshot_login.jpg)

---

## Highlights

- **Pure-Rust Cross-Platform Client** (`astonia_client/`): native **Vulkan / DirectX 12 / Metal** via `wgpu`, `winit 0.30` windowing/input, `fontdue` TrueType typography across every drawer & popup, `cargo xtask` builds, and headless QA tooling.
- **HDR Rendering Pipeline** (`astonia_client/src/shaders.wgsl`): 2.5D tile-space ray-traced shadows, path-traced GI, 64 dynamic lights, planar water reflections, volumetric ground fog, 4,096-slot GPU compute particles & weather, Dual-Kawase bloom, AMD CAS sharpening, Tilt-Shift DoF, live WGSL hot-reload (`Ctrl+R`), and `0.75×–2.0×` camera zoom.
- **Modern Dark-Fantasy ARPG UI**:
  - Painted UI suite (`24` assets in `Astonia_3_Client/moac/res/`) including 9-slice forged-iron & gold frames, gothic portrait niche, carved slot wells, dark cartography teleport map, and **refractive crystal HP & MP glass globes**.
  - **Silent FIFO item hover tooltips** on equipment, backpack, and container/shop items (zero chat spam; right-click still prints to chat).
  - Revamped paper-doll **Equipment & Bag** drawer, **Companion Party Frame**, bottom-up **WorldUnitPlate** bars, modernized **Color Toolbox / Tutor Hint / Teleport Network** popups, and **native Character Creation & Deletion** (`0xA3 0x01`).
  - **4-tab `F12` Settings** including **`4. World Rates`** for live tuning of server multipliers, speed bonus, skill cap, and Auto-VIP.
- **687 Curated HD Art Assets** (`Astonia_3_Client/gfx_hd/`):
  - **100% `IF_TAKE` inventory icon coverage** across gear, consumables, quest items, and loot.
  - **Environment Passes 1 & 2:** lush meadow grass, dirt/gravel paths, **3×3 world-space seamless flagstones**, mossy woodland floor, **3×3 sapphire arcane teleporter circle**, stone pillars/curbs/arches, oak ramparts & ladders, blue knight chests, carts, crates, riveted barrels, oak & pine trees.
- **Spatial Audio & Music** (`astonia_client/src/audio.rs`): 32-voice `cpal` mixer with acoustic wall occlusion, Schroeder stereo reverb, procedural crossfading chamber-string & Karplus-Strong harp score, and custom WAV overrides.
- **Pure-Rust Server Rewrite (Phases 1–10)** (`astonia_proto/` + `astonia_server/`):
  - **Embedded SQLite** (WAL mode, zero Docker, zero MariaDB) behind a `Store` trait with automatic periodic rolling backups (`--backup-interval-mins`, `--backup-on-start`, `/backup`), legacy MySQL + `depot_ppd` import, and graceful `/shutdown`.
  - **Multi-zone 34-area world** (`ZoneManager` lazily loading zones in-process), full combat/spells/caster AI/weapon skills, `IF_STEPACTION` floor triggers, wall switches, `driver=3` ball traps, **optional Bresenham LOS & dynamic world lighting** (`no_fog_of_war` toggle in `WorldRates`), **AI Companion**, **80-slot persistent Depot**, **Banking**, **Professions & Herbalism**, **Alchemy brewing & Orb/Metal enhancement**, **World Shrines**, **Military Ranks**, **Clans**, and **Offline Mail**.
  - **Declarative TOML quests** (`data/quests/*.toml` — Cameron, Aston, and 8 world regions, 21 quests total), hot-reloadable in-game via `/reloadquests` — no compiled C quest scripts.
  - **World Rates defaults:** `exp_multiplier = 1`, `gold_multiplier = 1`, `military_multiplier = 1`, `player_speed_bonus = 0` (vanilla), keeping `skill_max = 500`, `auto_vip = true`, and `no_fog_of_war = true` (QoL defaults).
- **Legacy Docker Server** (`Astonia_3_Server/`): kept intact behind `docker compose --profile legacy up -d` as the golden C reference (MariaDB 10.11, `chatserver`, `update_server`).

---

## Quick Start

### 1. Build & Play the Client
Requires **Rust** (plus VS Build Tools for `rc.exe` on Windows, auto-located by `xtask`):
```powershell
cargo xtask build                     # Builds release Astonia3(.exe) and moac(.exe)
cargo xtask test                      # Runs 66 client unit tests
cargo xtask verify                    # Runs fmt --check, lint, test-server, and test
cargo xtask play                      # Launches the client against 127.0.0.1:5556
cargo xtask play -server host:port    # Connect to a custom server/port (e.g. 127.0.0.1:5557)
cargo xtask qa [shot.png]             # Headless silent verification as QATest
```

### 2A. Run the Pure-Rust Server (SQLite, No Docker — Default Port 5556)
```powershell
cargo xtask test-server               # Runs astonia_proto (7) + astonia_server (33) tests
cargo xtask server-rs                 # Runs on 5556 (or pass --port 5557, --backup-on-start)
cargo xtask server                    # Optional: runs pure-Rust server in Docker (or: docker compose up -d --build)
```
Creates `astonia.db` automatically, loads `Astonia_3_Server/zones/1/above1.map` (plus other zones lazily) and `data/quests/*.toml`, and seeds `QATest`/`qatest` and `QAMage`/`qamage`.

### 2B. Run the Legacy Docker C Server (Reference Stack)
```powershell
docker compose --profile legacy up -d --build
```
Starts MariaDB (`merc`), `chatserver` (`5554`), `update_server` (`6214`), and all 34 areas (`5556–5589`). A seeded admin character (**`Ishtar`** / **`rene754`**) is ready out of the box, or create a new one:
```bash
docker compose exec server ./create_account
docker compose exec server ./create_character
```
Stop cleanly: `docker compose down` · Logs: `docker compose logs -f server`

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
- CLI flags: `--port <u16>` (`5556`), `--db <path>` (`astonia.db`), `--map <path>` (`Astonia_3_Server/zones/1/above1.map`), `--zones <dir>`, `--quests <dir>` (`data/quests`), `--import-sql <dump.sql>`, `--grant-admin <name>`, `--backup-interval-mins <u64>` (`60`), `--backup-on-start`
- Live commands (and `F12` → `4. World Rates`): `/rates`, `/rates set <exp|gold|military|speed|skill_max|auto_vip|fog|no_fog_of_war> <val>`, `/rates reset`, `/quests`, `/reloadquests`, `/teleport`, `/zone`, `/depot`, `/bank`, `/deposit`, `/withdraw`, `/companion`, `/prof`, `/enhance`, `/brew`, `/military`, `/clan`, `/mail`, `/tell`, `/shout`, `/ignore`, `/backup`, `/shutdown`, `/pos`, `/givexp <n>`, `/givegold <n>`
- Declarative quests: drop `*.toml` files in `data/quests/` (`starter.toml`, `cameron.toml`, `aston.toml`, `world_regions.toml`)

**Legacy Docker C server (`Astonia_3_Server`):**
- Env vars in `docker-compose.yml` or `.env`: `SERVER_IP` (`127.0.0.1`), `MYSQL_PASSWORD` (`flni1sbu`), `AREAS`, `ENABLE_UPDATE_SERVER` (`1`), `EXP_MULTIPLIER` (`100`), `GOLD_MULTIPLIER` (`50`), `MILITARY_MULTIPLIER` (`50`), `SKILL_MAX` (`500`), `PLAYER_SPEED_BONUS` (`360`), `AUTO_VIP` (`1`), `NO_FOG_OF_WAR` (`1`)
- AI Companion commands: `/companion warrior`, `/companion mage`, `/companion aggressive | defensive | passive | dismiss`

**Client overrides:**
- Sprites: `Astonia_3_Client/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`)
- Sound effects: `Astonia_3_Client/sfx_hd/%03d.wav`
- Music loops: `Astonia_3_Client/music/area_<id>.wav` (falls back to `music/default.wav`)

</details>

<details>
<summary><b>Repository Layout</b></summary>

- `astonia_proto/` — Shared wire-protocol constants, opcodes, password codec, and `WorldRates`
- `astonia_server/` — Pure-Rust server (`db.rs` SQLite, `world.rs`, `zones.rs`, `templates.rs`, `items.rs`, `companion.rs`, `quests.rs` TOML, `map.rs`, `wire.rs` TCP/zlib, `import.rs`)
- `data/quests/` — Declarative TOML quest definitions (`starter.toml`, `cameron.toml`, `aston.toml`, `world_regions.toml` — 21 quests)
- `astonia_client/` — Pure-Rust client (`display/`, `gui/`, `game/`, `net/`, `renderer/`, `sprite/`, `shaders.wgsl`)
- `Astonia_3_Client/gfx_hd/` — 687 curated HD PNG sprite replacements (inventory + environment)
- `Astonia_3_Client/moac/` — Embedded dark-fantasy UI assets (`res/`) and `sound.pak`
- `Astonia_3_Server/` — Legacy C server built in Docker (`companion.c`, `disk32.h`, zone data & modules)
- `xtask/` — Cross-platform build/check/fmt/lint/deny/test/verify/play/qa/server runner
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
