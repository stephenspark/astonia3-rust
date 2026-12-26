use super::*;
use crate::net::server_dispatch::{prefetch, process};
use crate::net::server_map::MAP_CELLS;

fn build_sv_text_packet(payload: &[u8]) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(3 + payload.len());
    pkt.push(9); // SV_TEXT
    let len = (payload.len() as u16).to_le_bytes();
    pkt.push(len[0]);
    pkt.push(len[1]);
    pkt.extend_from_slice(payload);
    pkt
}

fn cbytes_to_str(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

#[test]
fn truncated_variable_length_packets_return_none() {
    assert_eq!(sv_text(&[]), None);
    assert_eq!(sv_text(&[9, 5, 0, b'a', b'b']), None);
    assert_eq!(sv_conname(&[40, 10, b'x']), None);
    assert_eq!(sv_exit(&[19, 4, b'e']), None);
}

#[test]
fn sv_text_parses_look_name_and_description() {
    let p1 = build_sv_text_packet(b"#1Iron Sword");
    assert_eq!(sv_text(&p1), Some(p1.len()));
    let name = LOOK.with_borrow(|l| cbytes_to_str(&l.name));
    assert_eq!(name, "Iron Sword");

    let p2 = build_sv_text_packet(b"#2A sturdy blade.");
    assert_eq!(sv_text(&p2), Some(p2.len()));
    let desc = LOOK.with_borrow(|l| cbytes_to_str(&l.desc));
    assert_eq!(desc, "A sturdy blade.");
}

#[test]
fn sv_text_resets_and_updates_pent_strings() {
    let p3 = build_sv_text_packet(b"#3First");
    assert_eq!(sv_text(&p3), Some(p3.len()));
    let p4 = build_sv_text_packet(b"#4Second");
    assert_eq!(sv_text(&p4), Some(p4.len()));

    WORLD.with_borrow(|w| {
        assert_eq!(cbytes_to_str(&w.pent_str[0]), "First");
        assert_eq!(cbytes_to_str(&w.pent_str[1]), "Second");
    });

    // #3 must clear slots 1..7
    let p3_reset = build_sv_text_packet(b"#3Fresh");
    assert_eq!(sv_text(&p3_reset), Some(p3_reset.len()));
    WORLD.with_borrow(|w| {
        assert_eq!(cbytes_to_str(&w.pent_str[0]), "Fresh");
        assert_eq!(w.pent_str[1][0], 0);
    });
}

#[test]
fn sv_tickrate_sets_and_clamps() {
    let pkt60 = [54u8, 60u8];
    assert_eq!(sv_tickrate(&pkt60), Some(2));
    assert_eq!(crate::net::current_tickrate(), 60);

    let pkt_hi = [54u8, 250u8];
    assert_eq!(sv_tickrate(&pkt_hi), Some(2));
    assert_eq!(crate::net::current_tickrate(), 120);

    let pkt_lo = [54u8, 2u8];
    assert_eq!(sv_tickrate(&pkt_lo), Some(2));
    assert_eq!(crate::net::current_tickrate(), 12);

    let pkt24 = [54u8, 24u8];
    assert_eq!(sv_tickrate(&pkt24), Some(2));
    assert_eq!(crate::net::current_tickrate(), 24);
}

#[test]
fn sv_conname_copies_container_title() {
    let name = b"Wooden Chest";
    let mut pkt = Vec::with_capacity(2 + name.len());
    pkt.push(40);
    pkt.push(name.len() as u8);
    pkt.extend_from_slice(name);
    assert_eq!(sv_conname(&pkt), Some(pkt.len()));
    let stored = CON.with_borrow(|c| cbytes_to_str(&c.name));
    assert_eq!(stored, "Wooden Chest");
}

#[test]
fn dispatch_rejects_truncated_and_oob_packets_without_ub() {
    // Truncated fixed-length opcodes
    assert!(!prefetch(&[12, 1])); // SV_SETHP needs 3
    assert!(!process(&[12, 1]));
    assert!(!prefetch(&[14, 0, 1, 2])); // SV_SETITEM needs 10
    assert!(!process(&[14, 0, 1, 2]));

    // SV_MAP11 with out-of-bounds cell index == MAP_CELLS (formerly off-by-one UB)
    let oob_pos = (MAP_CELLS as u16).to_le_bytes();
    let bad_map = [64 + 128 + 16 + 32 + 1, oob_pos[0], oob_pos[1], 1, 0, 0, 0];
    assert!(!prefetch(&bad_map));
    assert!(!process(&bad_map));

    // SV_MAP11 truncated mid-payload
    let trunc_map = [64 + 128 + 16 + 32 + 1, 0, 0, 1, 2];
    assert!(!prefetch(&trunc_map));
    assert!(!process(&trunc_map));

    // SV_CEFFECT with invalid slot >= MAXEF (64)
    let bad_ef = [34, 64, 0, 0, 0, 0, 1, 0, 0, 0];
    assert!(!prefetch(&bad_ef));
    assert!(!process(&bad_ef));

    // SV_CONTAINER with out-of-range slot >= 110
    let bad_con = [22, 200, 1, 0, 0, 0];
    assert!(!process(&bad_con));

    // SV_TEXT with claimed length larger than buffer
    let bad_txt = [9, 50, 0, b'h', b'i'];
    assert!(!prefetch(&bad_txt));
    assert!(!process(&bad_txt));

    // Unknown opcode
    assert!(!prefetch(&[255]));
    assert!(!process(&[255]));

    // Reset kicked_out side effect for sibling tests on this thread
    NET.with_borrow_mut(|n| n.kicked_out = 0);
}

#[test]
fn sv_exit_records_disconnect_reason_and_esc_closes_f12() {
    let msg = b"Wrong username or password.";
    let mut pkt = Vec::with_capacity(2 + msg.len());
    pkt.push(19); // SV_EXIT
    pkt.push(msg.len() as u8);
    pkt.extend_from_slice(msg);
    assert_eq!(sv_exit(&pkt), Some(pkt.len()));
    let (kicked, reason) = NET.with_borrow(|n| {
        let end = n.disconnect_reason.iter().position(|&b| b == 0).unwrap_or(200);
        (n.kicked_out, String::from_utf8_lossy(&n.disconnect_reason[..end]).into_owned())
    });
    assert_eq!(kicked, 1);
    assert_eq!(reason, "Wrong username or password.");
    NET.with_borrow_mut(|n| {
        n.kicked_out = 0;
        n.disconnect_reason.fill(0);
    });

    // Default RenderConfig enables Action Keys, and Esc closes F12 overlay first.
    assert_eq!(crate::RenderConfig::new().action_keys, 1);
    crate::with_render_cfg(|c| c.show_overlay = 1);
    assert!(crate::gui::state::gui_keyproc(0x1B));
    assert_eq!(crate::render_cfg().show_overlay, 0);
}

#[test]
fn parse_speech_line_extracts_companion_and_npc_quotes() {
    assert_eq!(
        parse_speech_line("Seyan'Du Companion says: \"Steel and spell, bound to your side.\""),
        Some(("Seyan'Du Companion", "Steel and spell, bound to your side."))
    );
    assert_eq!(
        parse_speech_line("James says: \"Welcome to the Rust realm, traveler!\""),
        Some(("James", "Welcome to the Rust realm, traveler!"))
    );
    assert_eq!(parse_speech_line("[System] says: \"ignored\""), None);
    assert_eq!(parse_speech_line("Summoned Seyan'Du Companion."), None);
}

#[test]
fn thread_local_net_and_world_structs_stay_compact_for_linux_tls() {
    use crate::net::{NetConn, TickSync, WorldState};
    assert!(std::mem::size_of::<NetConn>() < 4096, "NetConn buffers must stay heap-allocated");
    assert!(std::mem::size_of::<TickSync>() < 4096, "TickSync queue must stay heap-allocated");
    assert!(
        std::mem::size_of::<WorldState>() < 16_384,
        "WorldState map/player arrays must stay heap-allocated"
    );
}
