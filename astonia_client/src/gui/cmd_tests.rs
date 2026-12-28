use super::*;

#[test]
fn atoi_bytes_handles_whitespace_signs_and_trailing_text() {
    unsafe {
        assert_eq!(atoi_bytes(c"42".as_ptr().cast()), 42);
        assert_eq!(atoi_bytes(c"   -17abc".as_ptr().cast()), -17);
        assert_eq!(atoi_bytes(c"\t+99".as_ptr().cast()), 99);
        assert_eq!(atoi_bytes(c"xyz".as_ptr().cast()), 0);
    }
}

#[test]
fn starts_with_matches_prefixes_accurately() {
    unsafe {
        assert!(starts_with(c"/set key".as_ptr().cast(), b"/set"));
        assert!(!starts_with(c"/save".as_ptr().cast(), b"/set"));
        assert!(starts_with(c"abc".as_ptr().cast(), b""));
    }
}

#[test]
fn update_user_keys_propagates_to_all_three_modifier_groups() {
    let saved = APP.with_borrow(|app| app.user_keys);
    let keys = *b"1234567890";
    APP.with_borrow_mut(|app| app.user_keys = keys);
    update_user_keys();
    KEYTAB.with_borrow(|kt| {
        for (i, &k) in keys.iter().enumerate() {
            let expected = k as i32;
            assert_eq!(kt[i].userdef, expected);
            assert_eq!(kt[i + 10].userdef, expected);
            assert_eq!(kt[i + 20].userdef, expected);
        }
    });
    APP.with_borrow_mut(|app| app.user_keys = saved);
    update_user_keys();
}

#[test]
fn cmd_proc_return_submits_and_clears_cmdline() {
    CMD_STATE.with_borrow_mut(|st| {
        st.cmdline.fill(0);
        st.cmdline[..5].copy_from_slice(b"hello");
        st.cmdcursor = 5;
        st.history.clear();
    });
    cmd_proc(CMD_RETURN);
    CMD_STATE.with_borrow(|st| {
        assert_eq!(st.cmdline[0], 0);
        assert_eq!(st.cmdcursor, 0);
        assert_eq!(st.history.first().map(Vec::as_slice), Some(&b"hello"[..]));
    });
}

#[test]
fn col_commands_only_intercept_bare_toolbox_and_pass_rgb_args_to_server() {
    POPUP_STATE.with_borrow_mut(|pop| {
        pop.show_color = 0;
        pop.show_cur = 0;
    });

    // `/col1 31 10 5` carries arguments -> must NOT be swallowed by client!
    let mut with_args = *b"/col1 31 10 5\0";
    let handled = client_cmd(with_args.as_mut_ptr().cast());
    assert_eq!(handled, 0, "/col1 with RGB args must pass through to server");
    assert_eq!(POPUP_STATE.with_borrow(|p| p.show_color), 0);

    // Bare `/col2` opens Color Toolbox on channel 1 (`c2`).
    let mut bare = *b"/col2\0";
    let handled_bare = client_cmd(bare.as_mut_ptr().cast());
    assert_eq!(handled_bare, 1);
    POPUP_STATE.with_borrow(|p| {
        assert_eq!(p.show_color, 1);
        assert_eq!(p.show_cur, 1);
    });
}
