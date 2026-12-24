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
