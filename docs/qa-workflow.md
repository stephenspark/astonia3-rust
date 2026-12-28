# QA, Hooks & CI Workflow

## Local Git Hooks (`lefthook.yml`)

Run `cargo xtask install-hooks` once after installing `lefthook` (and `taplo` via `cargo install taplo-cli --locked`):

- **`pre-commit`** (staged files only, in parallel): runs `rustfmt --edition 2024 --check` on staged `.rs` files (respecting `rustfmt.toml` with `newline_style = "Auto"`) and `taplo fmt --check` + `taplo check` on staged `.toml` files outside `data/zones/**`, blocking commits on any failure.
- **`pre-push`**: runs `cargo xtask lint`.
- For full local verification before pushing, run `cargo xtask verify` (which runs `fmt --check`, `lint`, `deny`, `test-server`, and `test`), plus `cargo test -p xtask` and `cargo build -p astonia_client` as applicable.

## Cross-Platform CI

- Every pull request and push to `main` runs `cargo check --workspace --all-targets` on `windows-latest` and `macos-latest` alongside the Linux `ci` (fmt, clippy, deny, tests) and `docker` build/boot smoke jobs.
- Run `cargo xtask check` locally for the fast workspace check equivalent.
- Full cross-platform builds and tests are available via `workflow_dispatch`.
- On Windows, `build.rs` locates `rc.exe` and SDK include dirs directly under `Windows Kits\10`, so `cargo xtask` does not require `vcvars64.bat`.
- **Close `Astonia3.exe` before running `cargo xtask build`**, or the final copy fails with a file-in-use error.

## Headless Visual QA Harness

For UI, rendering, shader, fog-of-war, camera, zoom, chat, tooltip, or art asset changes, run the client headlessly against a local server and inspect the captured PNG via `read_file` before declaring the change done:

```powershell
$env:MOAC_HIDDEN='1'
$env:MOAC_AUTOTEST='wait 2500; shot C:\path\to\scratch\check.png; stats; quit'
$p = Start-Process -FilePath .\Astonia3.exe -ArgumentList '-w','-s','-u','QATest','-p','qatest' -PassThru
$p.WaitForExit(20000) | Out-Null
Get-Content autotest.log
```

- Always pass `-u QATest -p qatest` (dedicated `sID=3`, `char ID=4` warrior QA account) or `-u QAMage -p qamage` (dedicated `sID=4`, `char ID=5` Lv.23 mage QA account with spells, mana & buffs) so headless runs never kick your active character.
- Pass `-server 127.0.0.1:5557` to target a separate local `astonia_server` instance (e.g. alongside a running Docker container).
- `MOAC_HIDDEN=1` keeps the window unshown and skips audio initialization.
- Supported `MOAC_AUTOTEST` commands (semicolon-separated): `wait <ms>`, `move <dx> <dy>`, `zoom <f32>`, `say <text>`, `drawer <n>`, `popup <color|tutor|tele|look|quests|shop|clear>`, `hover <inv|con|clear> [slot]`, `shot <path.png>`, `stats`, `quit`.
- Keep verification screenshots in the conversation `scratch/` directory (never commit temporary PNGs to the repo) and clean up any leftover `autotest.log`.
