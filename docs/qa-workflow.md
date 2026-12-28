# QA, Hooks & CI Workflow

## Local Git Hooks (`lefthook.yml`)

Run `cargo xtask install-hooks` once after installing `lefthook` (and `taplo` via `cargo install taplo-cli --locked`):

- **`pre-commit`** (staged files only, in parallel): runs `rustfmt --edition 2024 --check` on staged `.rs` files (respecting `rustfmt.toml` with `newline_style = "Auto"`) and `taplo fmt --check` + `taplo check` on staged `.toml` files outside `data/zones/**`, blocking commits on any failure.
- **`pre-push`**: runs `cargo xtask lint`.
- For full local verification before pushing, run `cargo xtask verify` (which runs `fmt --check`, `lint`, `deny`, `cargo test -p xtask`, `audit-art --ci`, `test-server`, and `test`), plus `cargo build -p astonia_client` as applicable.

## Cross-Platform CI

- Every pull request and push to `main` runs `cargo check --workspace --all-targets` on `windows-latest` and `macos-latest` alongside the Linux `ci` (fmt, clippy, deny, `xtask` tests, `audit-art --ci`, server & client tests) and `docker` build/boot smoke jobs.
- Run `cargo xtask check` locally for the fast workspace check equivalent.
- Full cross-platform builds and tests are available via `workflow_dispatch`.
- On Windows, `build.rs` locates `rc.exe` and SDK include dirs directly under `Windows Kits\10`, so `cargo xtask` does not require `vcvars64.bat`.
- **Close `Astonia3.exe` before running `cargo xtask build`**, or the final copy fails with a file-in-use error.

## Static HD Art Gate (`cargo xtask audit-art`)

Run before and after editing sprites under `assets/gfx_hd/`:

```powershell
cargo xtask audit-art --ci                              # Full 36-zone & 1,700+ PNG quality gate (~2s, no GPU)
cargo xtask audit-art --changed --sheet scratch\diff.png # Audit git-modified sprites + render labeled PAK | HD sheet
cargo xtask audit-art --ids 16243,40016 --sheet scratch\check.png
```

What `audit-art` validates automatically:
- **Runtime-resolved coverage:** parses all 36 `tiles.bin.z` across all 4 layers + `anim.rs` (`59xxx`/door) redirects + `is_cut_sprite()` cutaways + placed world items (`zone.toml`/`items.toml`). Enforces **100% coverage in Cameron (`Zone 1`)** and a **94.5% global floor**.
- **Map-topology wall-axis orientation:** infers `X-wall (\)` vs `Y-wall (/)` from neighbor walls in `tiles.bin.z` and verifies the upper-72% edge lean of every HD door, window, gate, fence, and arch (immune to `.pak` sandy floor bases).
- **2:1 wall prism geometry, 3-plane lighting & wall-family consistency:** validates exact `2:1` top-diamond fill, `.pak`-matched `top > left > right` sculptural lighting ratios, and uniform luminance/direction across 4-tile wall families.
- **Hygiene & atlas caps:** RGBA8 decode validity, `<= 512px` (`<= 256px` for `40×19` ground tiles), and trapped pure-white interior hole checks.

## Pure-Rust Art Slicing & Live Hot-Reload

- `cargo xtask slice-art` natively loads both `.png` and `.jpg`/`.jpeg` inputs (`zune-jpeg`):
  - `slice-art ground <src> <ids> [--axis-aligned]` — 3×3 seamless isometric ground tiles
  - `slice-art wall <src> <ids> [--dark]` — exact `2:1` isometric prism walls with `.pak`-matched 3-plane lighting
  - `slice-art prop <src> <id> [--cell RxC:r,c] [--flip-x] [--stretch] [--force]` — refuses to overwrite `2:1` prism walls without `--force` and warns on trapped white holes
  - `slice-art inspect <ids> <out.png>` — renders a labeled pure-Rust `PAK | HD` comparison sheet
  - `slice-art flip <ids>` — lossless horizontal flip in-place
- **Live HD Art Hot-Reload (`Ctrl+Shift+R`):** Press `Ctrl+Shift+R` in-game (or send `reload_hd` over autotest) to clear `PngDiskCache`, rescan `assets/gfx_hd/`, flush the GPU sprite atlas, and bump `map_static_generation` without restarting `Astonia3`. `Ctrl+R` reloads WGSL shaders; `F10` (or autotest `hd on` / `hd off`) toggles HD replacements vs. legacy `.pak`.

## Automated Multi-Zone Landmark Tour (`cargo xtask qa --tour`)

For UI, rendering, shader, lighting, camera, or art changes, run the self-contained landmark tour against an ephemeral local server and inspect the stitched `tour_sheet.png` via `read_file`:

```powershell
cargo xtask qa --tour --zone 1 --out scratch\qa_tour       # Cameron day/night tour (strictly 0 pak fallbacks)
cargo xtask qa --tour --zone 1 --ab --out scratch\qa_ab    # Include identical-frame Legacy .pak vs. HD A/B shots
cargo xtask qa --tour --out scratch\qa_world               # Full multi-biome tour across xtask/qa_tour.toml
```

- Spawns an isolated ephemeral `astonia_server --seed-qa --qa-commands` on a free localhost port with a temporary SQLite DB, runtime ephemeral password, and pinned Ed25519 pubkey (`ASTONIA_SERVER_PUBKEY`), so it never touches `astonia.db`, `known_servers.dat`, or a running server.
- `--qa-commands` is **OFF by default** in normal and Docker server runs; only the ephemeral tour server enables it so `QATest`/`QAMage` can execute `/zone`, `/tp`, and `/time <day|dusk|night|auto>`.
- Connects via `MOAC_HIDDEN=1` + `MOAC_AUTOTEST_ADDR=127.0.0.1:0`, waits for `hd_pending == 0`, asserts `pak_fallbacks <= max_pak_fallbacks` at every landmark, captures day/night PNGs, and stitches `tour_sheet.png`.

## Single-Shot Headless QA (`MOAC_AUTOTEST`)

For targeted single-screen checks against an already-running local server:

```powershell
cargo xtask qa --server 127.0.0.1:5557 --wait 2500 scratch\check.png
```

- Supported `MOAC_AUTOTEST` / TCP control verbs: `wait <ms>`, `move <dx> <dy>`, `zoom <f32>`, `say <text>`, `drawer <n>`, `popup <color|tutor|tele|look|quests|shop|clear>`, `hover <inv|con|clear> [slot]`, `reload_hd`, `hd <on|off>`, `shot <path.png>`, `stats`, `state`, `quit`.
- `stats` and TCP `state` JSON report live `hd_hits`, `hd_pending`, and exact on-screen `pak_fallbacks` sprite IDs.
- Keep verification screenshots in the conversation `scratch/` directory (never commit temporary PNGs to the repo) and clean up any leftover `autotest.log`.
