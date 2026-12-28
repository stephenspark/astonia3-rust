# Hard-Won Gotchas

Protocol, rendering, server-simulation, and cross-platform invariants that have caused subtle bugs in the past.

## Wire Protocol & Security

- **Server chat color escapes are Latin-1 `0xB0` (`DDT_BYTE`), NOT UTF-8.** Never pass raw `SV_TEXT` bytes through `to_string_lossy()` before `dd_add_text_bytes(&[u8])`, or `0xB0` becomes U+FFFD and literal `c0`/`c1`/`c3`/`c4` codes appear in chat.
- **`CL_TEXT` is length-prefixed**, NOT bare null-terminated: `[CL_TEXT, len_including_nul, bytes..., 0]` (`2 + pkt[1]` total bytes).
- **Server frame splits must land on command boundaries:** never slice `FrameEncoder`'s pending buffer mid-`SV_MAP11`, or client `prefetch` aborts with `2 PANIC! size=-2`.
- **Authenticated v2 handshake:** `astonia_proto::crypto` requires Ed25519 server identity authentication (`HANDSHAKE_MAGIC = [0xA3, 0xE1, 0x02, 0x00]`). Never downgrade or skip `ServerKeyPolicy` verification; pass `ASTONIA_SERVER_PUBKEY` for deterministic pinning or let TOFU record keys in `known_servers.dat`.
- **Clan IDs are `i64` server-side:** Never clamp `clan_id` to `u8`/`250` for DB queries, chat routing, or officer authorization. Only the cosmetic 1-byte nameplate badge in `SV_NAME` / `VisibleChar.clan` wraps into `1..=250`.

## Server Simulation & Concurrency

- **Spatial `npc_pos` dual-tile invariant:** `begin_npc_walk` inserts the destination tile while retaining the origin tile in `npc_pos`. Every spatial query (`World::for_each_npc_in_radius`) MUST filter `npc.x == tx && npc.y == ty` so walking NPCs are visited once.
- **Social event cooldowns:** Deferred `SocialEvent` combat actions (`DuelStrike`, `HealPlayer`, `BlessPlayer`) must re-check `combat_cooldown > 0 || tick < frozen_until_tick` immediately before execution so packet batching within one frame cannot bypass cooldowns.
- **Persistent rate limits & async I/O:** Keep mail/clan-create cooldowns in server-wide `CooldownTable` (never ephemeral `ClientSession`), release `CHAR_SAVE_EPOCHS` before SQLite writes, route tick-thread saves through `DbWorker`, and keep Argon2id auth on `AuthWorker`.
- **Light scale is inverted:** `DDFX_BRIGHT = 0` (brightest) to `DDFX_NLIGHT = 15` (darkest). In `CMap`, `rlight == 0` means unseen / out-of-LOS, so `astonia_server` sends `CMF_VISIBLE (16) | 1..=6` (never `15` for lit tiles).

## Client Rendering, Picking & UI

- **`DIST = 60` (`121×121` grid) is synchronized across client and server** (`astonia_proto::DIST` and `net::server_map::DIST`). `game::display_list::make_quick` iterates the **Manhattan diamond** `|mx - DIST| + |my - DIST| <= DIST`, not the full square.
- **Zoom & mouse picking:** Default and reset zoom is `0.75×` (`0.75×`–`2.0×`). `hd_unproject_world` must stay the exact inverse of `renderer::scene::map_lx`/`map_ly` (`py = 270.0 - VIEW.y_offset as f32 * 0.5`), and `gui/pick.rs` functions (`get_near_ground`, `get_near_item`, `get_near_char`) must use their `(x, y)` args, not raw `INPUT.mousex/y`.
- **Hover tooltip suppression & comparison:** `gui/tooltip.rs` uses a FIFO queue (`SILENT_TTL_MS = 2000`) because batched server replies can take ~250–350 ms; manual right-click looks call `mark_manual_look()` in `gui/actions.rs` so chat output stays intact. Keep server `item_wear_slot_label` labels in sync with client `parse_equip_slot_line`.
- **Photo Mode overlay pass:** Pass 5 in `renderer/ui/frame.rs` skips gameplay HUD/legacy panels during Photo Mode using `photo_overlay_batch_start` so exit banners, F12 settings, and the Disconnect recovery modal stay visible and clickable (never hide interactive overlays while keeping their hit-tests active).
- **Frame pacing:** Keep `LOOP_STATE.next_render_ms` continuous across server ticks in `gui/event_loop.rs`; `GameLoop::step()` returns the next wake `Instant` for `winit`'s `ControlFlow::WaitUntil`.
- **Map generation gating:** `bzero_client(1)` must call `bump_map_generation()` so zone changes and reconnects invalidate cached RT/minimap/occlusion grids.

## Cross-Platform & Git Hygiene

- **Cross-platform parity:** Clipboard paste uses `arboard` via `platform::read_clipboard_text()`, and client unique-ID persistence uses `unique.dat` on all platforms (`windows-sys` and `raw-window-handle` are no longer direct dependencies). Keep any platform-specific `extern "system"` hooks (such as `app.rs` timer resolution/crash filter) strictly behind `#[cfg(windows)]`.
- **`.gitignore`:** `/game/` is anchored to the repo root so `astonia_client/src/game/mod.rs` remains tracked. `/Astonia3.exe`, `/target/`, `*.db*`, `*.log`, `*.dat`, `*.key`, and `astonia_launcher.ini` are ignored.
