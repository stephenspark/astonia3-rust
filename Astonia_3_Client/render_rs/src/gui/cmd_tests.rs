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
    unsafe {
        let saved = APP.user_keys;
        APP.user_keys = *b"1234567890";
        update_user_keys();
        let kt = &*(&raw const keytab);
        for i in 0..10 {
            let expected = APP.user_keys[i] as i32;
            assert_eq!(kt[i].userdef, expected);
            assert_eq!(kt[i + 10].userdef, expected);
            assert_eq!(kt[i + 20].userdef, expected);
        }
        APP.user_keys = saved;
        update_user_keys();
    }
}
