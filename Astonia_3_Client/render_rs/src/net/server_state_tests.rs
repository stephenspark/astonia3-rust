use super::*;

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
fn sv_text_null_returns_header_size() {
    assert_eq!(sv_text(std::ptr::null()), 3);
    assert_eq!(sv_conname(std::ptr::null()), 2);
    assert_eq!(sv_exit(std::ptr::null()), 2);
}

#[test]
fn sv_text_parses_look_name_and_description() {
    let p1 = build_sv_text_packet(b"#1Iron Sword");
    assert_eq!(sv_text(p1.as_ptr()), p1.len() as i32);
    let name = unsafe { cbytes_to_str(&*(&raw const LOOK.name)) };
    assert_eq!(name, "Iron Sword");

    let p2 = build_sv_text_packet(b"#2A sturdy blade.");
    assert_eq!(sv_text(p2.as_ptr()), p2.len() as i32);
    let desc = unsafe { cbytes_to_str(&*(&raw const LOOK.desc)) };
    assert_eq!(desc, "A sturdy blade.");
}

#[test]
fn sv_text_resets_and_updates_pent_strings() {
    let p3 = build_sv_text_packet(b"#3First");
    sv_text(p3.as_ptr());
    let p4 = build_sv_text_packet(b"#4Second");
    sv_text(p4.as_ptr());

    unsafe {
        assert_eq!(cbytes_to_str(&(*(&raw const WORLD.pent_str))[0]), "First");
        assert_eq!(cbytes_to_str(&(*(&raw const WORLD.pent_str))[1]), "Second");
    }

    // #3 must clear slots 1..7
    let p3_reset = build_sv_text_packet(b"#3Fresh");
    sv_text(p3_reset.as_ptr());
    unsafe {
        assert_eq!(cbytes_to_str(&(*(&raw const WORLD.pent_str))[0]), "Fresh");
        assert_eq!((*(&raw const WORLD.pent_str))[1][0], 0);
    }
}

#[test]
fn sv_tickrate_sets_and_clamps() {
    let pkt60 = [54u8, 60u8];
    sv_tickrate(pkt60.as_ptr());
    assert_eq!(crate::net::current_tickrate(), 60);

    let pkt_hi = [54u8, 250u8];
    sv_tickrate(pkt_hi.as_ptr());
    assert_eq!(crate::net::current_tickrate(), 120);

    let pkt_lo = [54u8, 2u8];
    sv_tickrate(pkt_lo.as_ptr());
    assert_eq!(crate::net::current_tickrate(), 12);

    let pkt24 = [54u8, 24u8];
    sv_tickrate(pkt24.as_ptr());
    assert_eq!(crate::net::current_tickrate(), 24);
}

#[test]
fn sv_conname_copies_container_title() {
    let name = b"Wooden Chest";
    let mut pkt = Vec::with_capacity(2 + name.len());
    pkt.push(0);
    pkt.push(name.len() as u8);
    pkt.extend_from_slice(name);
    assert_eq!(sv_conname(pkt.as_ptr()), pkt.len() as i32);
    let stored = unsafe { cbytes_to_str(&*(&raw const CON.name)) };
    assert_eq!(stored, "Wooden Chest");
}
