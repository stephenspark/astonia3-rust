use super::*;

fn reset_outbuf() {
    NET.with_borrow_mut(|n| {
        n.outused = 0;
        n.outbuf.fill(0);
    });
}

fn sent_bytes() -> Vec<u8> {
    NET.with_borrow(|n| {
        let len = n.outused as usize;
        n.outbuf[..len].to_vec()
    })
}

#[test]
fn cmd_move_encodes_opcode_and_le_coords() {
    reset_outbuf();
    cmd_move(0x0102, 0x0304);
    assert_eq!(sent_bytes(), vec![CL_MOVE, 0x02, 0x01, 0x04, 0x03]);
}

#[test]
fn cmd_swap_and_use_inv_encode_single_u8() {
    reset_outbuf();
    cmd_swap(12);
    cmd_use_inv(3);
    assert_eq!(sent_bytes(), vec![CL_SWAP, 12, CL_USE_INV, 3]);
}

#[test]
fn cmd_take_and_fastsell_encode_expected_bytes() {
    reset_outbuf();
    cmd_take(10, 20);
    cmd_fastsell(7);
    assert_eq!(sent_bytes(), vec![CL_TAKE, 10, 0, 20, 0, CL_FASTSELL, 7]);
}

#[test]
fn client_send_ignores_null_or_non_positive_len() {
    reset_outbuf();
    client_send(std::ptr::null(), 10);
    client_send([1u8, 2, 3].as_ptr() as *const c_void, 0);
    client_send([1u8, 2, 3].as_ptr() as *const c_void, -5);
    assert_eq!(sent_bytes(), Vec::<u8>::new());
}

#[test]
fn is_char_ceffect_recognizes_burn_potion_freeze_and_poison_curse() {
    assert_eq!(is_char_ceffect(9), 1); // CEF_BLESS
    assert_eq!(is_char_ceffect(11), 1); // CEF_FREEZE
    assert_eq!(is_char_ceffect(12), 1); // CEF_BURN
    assert_eq!(is_char_ceffect(14), 1); // CEF_POTION
    assert_eq!(is_char_ceffect(18), 1); // CEF_CURSE (Poison)
    assert_eq!(is_char_ceffect(2), 0); // CEF_BALL (projectile)
}

#[test]
fn exp2level_delegates_to_proto_and_clamps_non_positive() {
    assert_eq!(exp2level(-100), 1);
    assert_eq!(exp2level(0), 1);
    assert_eq!(exp2level(1), 1);
    assert_eq!(exp2level(16), 2);
    assert_eq!(exp2level(81), 3);
    assert_eq!(exp2level(10_000), 10);
    assert_eq!(exp2level(306_800), 23);
}
