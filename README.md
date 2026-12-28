# Astonia 3 Rust

A pure-Rust 64-bit **`wgpu`** HD remaster client and **SQLite/TOML** game server for **Astonia 3**. Built with **`winit 0.30`**, **`fontdue`**, **`cpal`**, **`rusqlite`**, and **`cargo xtask`** tooling — zero C runtime files, zero MariaDB, zero SDL2, zero CMake.

![Astonia 3 Rust — In-Game Remaster & Modern Dark-Fantasy HUD](docs/screenshot_remaster.jpg)
*Dynamic Native viewport in the starting courtyard — Vulkan HDR lighting, 2.5D shadows, `DIST=60` view range, Pass 1 & 2 HD environment art (3×3 seamless flagstones, 3×3 sapphire arcane pad, oak ramparts, chests, barrels, carts, and trees), TrueType modern HUD, refractive crystal HP/MP globes, companion bar, and `121×121` live radar at 165 FPS.*

![Astonia 3 Rust — Twilight Citadel Login Screen](docs/screenshot_login.jpg)

---

## Highlights

- **Pure-Rust Cross-Platform Client** (`astonia_client/`): native **Vulkan / DirectX 12 / Metal** via `wgpu`, `winit 0.30` windowing/input, `fontdue` TrueType typography across every drawer & popup, non-blocking background TCP/TLS-style handshakes, map-generation-gated RT/minimap uploads, `cargo xtask` builds, and headless QA tooling.
- **HDR Rendering Pipeline** (`astonia_client/src/shaders.wgsl`): 2.5D tile-space ray-traced shadows, path-traced GI, 64 dynamic lights, planar water reflections, volumetric ground fog, 4,096-slot GPU compute particles & weather, Dual-Kawase bloom, AMD CAS sharpening, Tilt-Shift DoF, live WGSL hot-reload (`Ctrl+R`), `0.75×–2.0×` camera zoom, and Photo Mode (`Ctrl+P`, `Esc` to exit).
- **Modern Dark-Fantasy ARPG UI**:
  - Painted UI suite (`25` PNG assets in `assets/ui/`) including 9-slice forged-iron & gold frames, gothic portrait niche, carved slot wells, dark cartography teleport map, and **refractive crystal HP & MP glass globes**.
  - **Silent FIFO item hover tooltips with Side-by-Side Equipped Gear Comparison** across backpack, depot, and merchant shop items (green/red stat deltas + `"EQUIPPED (<SLOT>)"` card; zero chat spam; right-click still prints to chat).
  - **Two-step Bag Junk confirmation** (`"Junk"` → `"Sure?"`), **Merchant Buyback** (`Buyback` shop header button + `/buyback`), **4-mode Auto-Loot filters** (`Off` / `All` / `Valuables` / `Rare+`), and live `/col1`–`/col3` character dye customization.
  - Revamped paper-doll **Equipment & Bag** drawer, **Companion Party Frame**, bottom-up **WorldUnitPlate** bars, modernized **Color Toolbox / Tutor Hint / Teleport Network** popups, and **native Character Creation & Deletion**.
  - **4-tab `F12` Settings** (`1. Lighting`, `2. VFX & Audio`, `3. Controls`, `4. Dev & Rates`) with full preference persistence in `astonia_settings.ini`, **interactive keybind remapping** + `Reset Keys`, and live admin World Rates tuning.
- **687 Curated HD Art Assets** (`assets/gfx_hd/`):
  - **100% `IF_TAKE` inventory icon coverage** across gear, consumables, quest items, and loot, loaded via a cache-first fast path.
  - **Environment Passes 1 & 2:** lush meadow grass, dirt/gravel paths, **3×3 world-space seamless flagstones**, mossy woodland floor, **3×3 sapphire arcane teleporter circle**, stone pillars/curbs/arches, oak ramparts & ladders, blue knight chests, carts, crates, riveted barrels, oak & pine trees.
- **Non-Blocking Spatial Audio & Music** (`astonia_client/src/audio.rs`): 32-voice `cpal` mixer with zero-allocation real-time callbacks, background WAV/PAK loading, acoustic wall occlusion, Schroeder stereo reverb, procedural crossfading chamber-string & Karplus-Strong harp score, and custom WAV overrides.
- **Pure-Rust Server & Authenticated Transport** (`astonia_proto/` + `astonia_server/`):
  - **Authenticated Encrypted Transport:** Protocol v2 (`X25519` + `Ed25519` server identity keys + `ChaCha20-Poly1305` AEAD) with key pinning (`ASTONIA_SERVER_PUBKEY`) or SSH-style TOFU (`known_servers.dat`) to block active MITM attacks.
  - **Non-Blocking 60 Hz Architecture:** Dedicated `AuthWorker` for off-tick Argon2id auth, `DbWorker` for async SQLite character saves, background preloading of all 36 zones, spatial NPC/item indices, reusable framing buffers, buffered non-blocking TCP writes, and reconnect-safe cooldowns.
  - **Embedded SQLite** (WAL mode, zero Docker, zero MariaDB) behind a `Store` trait with automatic periodic rolling backups (`--backup-interval-mins`, `--backup-on-start`, `/backup`) and graceful `/shutdown`.
  - **Multi-zone 36-area world** (`ZoneManager` loading `zone.toml` + zlib-compressed `A3MP` `tiles.bin.z` + `items.toml`/`chars.toml`, ~6.6 MB total), full combat/spells/caster AI/weapon skills, `IF_STEPACTION` floor triggers, wall switches, `driver=3` ball traps, **optional symmetric shadowcasting FOV & dynamic world lighting** (`no_fog_of_war` toggle in `WorldRates`), **AI Companion**, **80-slot persistent Depot**, **Banking**, **Professions & Herbalism**, **Alchemy brewing & Orb/Metal enhancement**, **World Shrines**, **Military Ranks**, **64-bit Clans**, and **Offline Mail**.
  - **Declarative TOML quests** (`data/quests/*.toml`), hot-reloadable in-game via `/reloadquests`.
  - **World Rates defaults:** `exp_multiplier = 1`, `gold_multiplier = 1`, `military_multiplier = 1`, `player_speed_bonus = 0` (vanilla), keeping `skill_max = 500`, `auto_vip = true`, and `no_fog_of_war = true` (QoL defaults).
  - **Optional Docker image:** standalone container (`Dockerfile`) with quests and all 36 zones baked in.

---

## Quick Start

### 1. Build & Play the Client
Requires **Rust** (plus VS Build Tools for `rc.exe` on Windows, auto-located by `xtask`):
```powershell
cargo xtask build                     # Builds release Astonia3(.exe) in repo root
cargo xtask test                      # Runs client unit tests (including WGSL pipeline validation)
cargo xtask verify                    # Runs fmt --check, lint, deny, test-server, and test
cargo xtask play                      # Launches the client against 127.0.0.1:5556
cargo xtask play -server host:port    # Connect to a custom server/port (e.g. 127.0.0.1:5557)
cargo xtask qa [shot.png]             # Headless silent verification as QATest
```

### 2. Run the Server (SQLite, No Docker — Default Port 5556)
```powershell
cargo xtask test-server               # Runs astonia_proto + astonia_server unit tests
cargo xtask server-rs                 # Runs on 5556 (or pass --port 5557, --backup-on-start)
cargo xtask server                    # Optional: runs pure-Rust server in Docker (or: docker compose up -d --build)
```
Creates `astonia.db` and `astonia.identity.key` (Ed25519 server identity) automatically, loads `data/zones/1/zone.toml` (and preloads remaining zones asynchronously) and `data/quests/*.toml`, and optionally seeds QA accounts (`--seed-qa`).

---

<details>
<summary><b>In-Game Hotkeys</b></summary>

| Key | Action |
|---|---|
| `Hover Item` | Silent obsidian item tooltip with side-by-side equipped gear comparison & stat deltas; right-click still prints to chat |
| `Hold Alt` / `Ctrl` / `Shift` | Show `ALT \| Spells`, `CTRL \| Target`, or `SHIFT \| Items` ribbon (`Alt` also highlights nearby units & loot) |
| `Tab` / `Shift+Tab` | Cycle & lock nearby targets (ground ring + top-center Target Frame) |
| `E` / `Space` (remappable) | Smart Interact: loot, use door/chest/shrine, attack target, or greet NPC (also `Ctrl+E`/`Ctrl+Space`) |
| `G` / `I` / `K` / `C` / `M` / `1–4` (remappable) | Quick Loot / Bag & Gear / Skills / Actions / Zone Map / Quick Slots 1–4 (customize in `F12` → `3. Controls`) |
| `Ctrl + Mouse Wheel` / `Ctrl + 0` | Camera zoom (`0.75×`–`2.0×`) / reset to `0.75×` |
| `Ctrl + M` / `Ctrl + P` / `Esc` | Toggle Radar Minimap / Photo Mode / Close active panel or exit Photo Mode |
| `F5` – `F8` | Cycle Post-FX / toggle interpolation / FPS pill / TTF vs. bitmap fonts |
| `F9` / `F10` / `F11` / `F12` | Toggle viewport mode / `gfx_hd/` sprites / fullscreen / Settings & Dev Rates |
| `Ctrl + R` | Hot-reload `shaders.wgsl` from disk |
| `Ctrl + =` / `-` · `Ctrl + ]` / `[` | Adjust SFX / Music volume |

</details>

<details>
<summary><b>Server Tuning, Quests & Custom Asset Overrides</b></summary>

**Pure-Rust server (`astonia_server`):**
- CLI flags: `--port <u16>` (`5556`), `--db <path>` (`astonia.db`), `--map <path>` (`data/zones/1/zone.toml`), `--zones <dir>`, `--quests <dir>` (`data/quests`), `--grant-admin <name>`, `--backup-interval-mins <u64>` (`60`), `--backup-on-start`, `--seed-qa`
- Environment variables: `ASTONIA_IDENTITY_KEY` (server Ed25519 key path), `ASTONIA_SERVER_PUBKEY` (64-char hex pin on client)
- Live commands (and `F12` → `4. Dev & Rates`): `/rates`, `/rates set <exp|gold|military|speed|skill_max|auto_vip|fog|no_fog_of_war> <val>`, `/rates reset`, `/autoloot [off|all|valuables|rare]`, `/selljunk`, `/buyback [list|<n>]`, `/col1..3 <R> <G> <B> [glossy]`, `/quests`, `/reloadquests`, `/teleport`, `/zone`, `/depot`, `/bank`, `/deposit`, `/withdraw`, `/companion`, `/prof`, `/enhance`, `/brew`, `/military`, `/clan`, `/mail`, `/tell`, `/shout`, `/ignore`, `/backup`, `/shutdown`, `/pos`, `/givexp <n>`, `/givegold <n>`
- AI Companion commands: `/companion warrior`, `/companion mage`, `/companion aggressive | defensive | passive | dismiss`
- Declarative content: `data/quests/*.toml` and `data/zones/<id>/{zone,items,chars}.toml` + `tiles.bin.z`

**Client overrides:**
- Sprites: `assets/gfx_hd/<bucket>/<sprite_id>.png` (`bucket = floor(sprite_id / 1000)`)
- Sound effects: `assets/sfx_hd/%03d.wav`
- Music loops: `assets/music/area_<id>.wav` (falls back to `assets/music/default.wav`)

</details>

<details>
<summary><b>Repository Layout & Developer Docs</b></summary>

- `astonia_proto/` — Shared wire-protocol constants, opcodes, Ed25519+X25519 AEAD transport, and `WorldRates`
- `astonia_server/` — Pure-Rust 60 Hz server (`db/`, `world/`, `zones.rs`, `templates.rs`, `items.rs`, `companion.rs`, `quests.rs`, `map.rs`, `wire/`, `security.rs`)
- `data/quests/` — Declarative TOML quest definitions
- `data/zones/` — 36 zones (`zone.toml` spawns, zlib-compressed `tiles.bin.z`, `items.toml`, `chars.toml`) + `generic/` templates
- `assets/` — Game client assets: `.pak` sprite packs (`gfx/`), 687 HD PNG overrides (`gfx_hd/`), 25 embedded UI/cursor/icon PNGs (`ui/`), and `sound.pak`
- `astonia_client/` — Pure-Rust client (`display/`, `gui/`, `game/`, `net/`, `renderer/`, `sprite/`, `res/`, `shaders.wgsl`)
- `xtask/` — Cross-platform build/check/fmt/lint/deny/test/verify/play/qa/server runner
- `docs/` — Developer guides: [architecture.md](docs/architecture.md), [qa-workflow.md](docs/qa-workflow.md), [gotchas.md](docs/gotchas.md)

</details>

---

## Credits & License

Based on the **Astonia 3** engine by **Daniel Brockhaus** ([brockhaus.org](https://brockhaus.org)), originally forked from [eddoww/astonia3](https://github.com/eddoww/astonia3) by **Edwin de Jong**.

> The software is provided "as is" without warranty of any kind.
>
> You are free to use it as you see fit, as long as you give proper credit ("is based on the Astonia 3 engine by Daniel Brockhaus" with a link to brockhaus.org).
>
> If you make money with it, Daniel asks that you donate 10% of the revenue to a charity of your choice. Above US$100,000/year, contact `daniel at brockhaus dot org` for a commercial license.
