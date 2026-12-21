use super::*;

#[test]
fn atoi_bytes_handles_whitespace_signs_and_trailing_text() {
    unsafe {
        assert_eq!(atoi_bytes(b"42\0".as_ptr()), 42);
        assert_eq!(atoi_bytes(b"   -17abc\0".as_ptr()), -17);
        assert_eq!(atoi_bytes(b"\t+99\0".as_ptr()), 99);
        assert_eq!(atoi_bytes(b"xyz\0".as_ptr()), 0);
    }
}

#[test]
fn starts_with_matches_prefixes_accurately() {
    unsafe {
        assert!(starts_with(b"/set key\0".as_ptr(), b"/set"));
        assert!(!starts_with(b"/save\0".as_ptr(), b"/set"));
        assert!(starts_with(b"abc\0".as_ptr(), b""));
    }
}

#[test]
fn update_user_keys_propagates_to_all_three_modifier_groups() {
    unsafe {
        let saved = APP.user_keys;
        APP.user_keys = [b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'0'];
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
