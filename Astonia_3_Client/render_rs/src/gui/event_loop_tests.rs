use super::*;

#[test]
fn compute_tick_interval_tracks_dynamic_tickrates_and_corrects_drift() {
    let mpt24 = 1000.0 / 24.0;
    assert!((compute_tick_interval_ms(1, 24) - mpt24).abs() < 1e-6);
    assert!((compute_tick_interval_ms(2, 24) - mpt24).abs() < 1e-6);
    assert!(compute_tick_interval_ms(0, 24) > mpt24);
    assert!(compute_tick_interval_ms(3, 24) < mpt24);
    assert!(compute_tick_interval_ms(5, 24) < compute_tick_interval_ms(3, 24));

    let mpt60 = 1000.0 / 60.0;
    assert!((compute_tick_interval_ms(1, 60) - mpt60).abs() < 1e-6);
    assert!((compute_tick_interval_ms(2, 60) - mpt60).abs() < 1e-6);
    assert!(compute_tick_interval_ms(0, 60) > mpt60);
    assert!(compute_tick_interval_ms(3, 60) < mpt60);
    assert!(compute_tick_interval_ms(5, 60) < compute_tick_interval_ms(3, 60));
}

#[test]
fn handle_char_blocks_alt_and_ctrl_digits_from_chat() {
    unsafe {
        crate::gui::cmd::CMD_STATE.cmdline[0] = 0;
    }
    platform::set_modifiers(false, false, true);
    handle_char('1');
    platform::set_modifiers(false, true, false);
    handle_char('2');
    platform::set_modifiers(false, false, false);
    unsafe {
        assert_eq!(crate::gui::cmd::CMD_STATE.cmdline[0], 0);
    }
}
