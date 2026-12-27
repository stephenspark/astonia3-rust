use super::*;

fn test_fixture_token(seed: u8, len: usize) -> String {
    (0..len).map(|i| char::from(b'a' + (seed.wrapping_add(i as u8) % 26))).collect()
}

#[test]
fn create_packet_encodes_magic_flags_and_credentials_for_aead_transport() {
    let pw = test_fixture_token(0, 6);
    let flag_pw = test_fixture_token(1, 4);
    let pkt = encode_create_packet(
        "Aldric",
        &pw,
        "hero@example.com",
        CharClass::Mage,
        CharGender::Female,
    );
    assert_eq!(pkt.len(), CREATE_PKT_LEN);
    assert_eq!(&pkt[0..3], &[0xA3, 0x01, ACCT_OP_CREATE]);
    assert_eq!(pkt[3], astonia_proto::CREATE_FLAG_FEMALE | astonia_proto::CREATE_FLAG_MAGE);
    assert_eq!(
        encode_create_packet("A", &flag_pw, "a@b", CharClass::Warrior, CharGender::Male)[3],
        0
    );
    assert_eq!(
        encode_create_packet("A", &flag_pw, "a@b", CharClass::Warrior, CharGender::Female)[3],
        astonia_proto::CREATE_FLAG_FEMALE
    );
    assert_eq!(
        encode_create_packet("A", &flag_pw, "a@b", CharClass::Mage, CharGender::Male)[3],
        astonia_proto::CREATE_FLAG_MAGE
    );
    assert_eq!(&pkt[4..10], b"Aldric");
    assert_eq!(pkt[10], 0);
    assert_eq!(&pkt[44..50], pw.as_bytes());
    assert_eq!(pkt[50], 0);
    assert_eq!(&pkt[60..76], b"hero@example.com");
}

#[test]
fn delete_packet_encodes_magic_and_credentials() {
    let pw = test_fixture_token(2, 5);
    let pkt = encode_delete_packet("Aldric", &pw);
    assert_eq!(pkt.len(), DELETE_PKT_LEN);
    assert_eq!(&pkt[0..4], &[0xA3, 0x01, ACCT_OP_DELETE, 0]);
    assert_eq!(&pkt[4..10], b"Aldric");
    assert_eq!(&pkt[44..49], pw.as_bytes());
    assert_eq!(pkt[49], 0);
}

#[test]
fn launcher_ini_never_writes_plaintext_passwords() {
    let cfg = LauncherConfig {
        username: "Aldric".into(),
        password: "supersecretpassword".into(),
        server: "127.0.0.1:5556".into(),
        save_pwd: true,
        profiles: vec![SavedProfile {
            name: "Aldric".into(),
            password: "supersecretpassword".into(),
        }],
        ..Default::default()
    };
    let ini = format_launcher_ini(&cfg);
    assert!(ini.contains("profile=Aldric\n"));
    assert!(!ini.contains("supersecretpassword"));
}

#[test]
fn parse_account_response_skips_leading_realtime_bytes() {
    let mut raw = vec![0x45, 36, 1, 2, 3, 4]; // simulated framed SV_REALTIME
    let msg = b"Character created.";
    raw.extend_from_slice(&[0xA3, 0xAC, 0, msg.len() as u8]);
    raw.extend_from_slice(msg);
    assert_eq!(parse_account_response(&raw), Some((0, "Character created.".to_string())));

    // Incomplete trailer returns None
    assert_eq!(parse_account_response(&raw[..raw.len() - 3]), None);
    // Error status preserved
    let mut err = vec![0xA3, 0xAC, 2, 5];
    err.extend_from_slice(b"Taken");
    assert_eq!(parse_account_response(&err), Some((2, "Taken".to_string())));
}

#[test]
fn delete_arms_only_on_exact_name_and_password() {
    let mut st = LoginState {
        delete_name: "Aldric".to_string(),
        delete_password: "pw".to_string(),
        ..Default::default()
    };
    assert!(!st.is_delete_armed());

    st.delete_confirm = "aldric".to_string(); // wrong case
    assert!(!st.is_delete_armed());

    st.delete_confirm = "Aldric".to_string();
    assert!(st.is_delete_armed());

    st.delete_password.clear();
    assert!(!st.is_delete_armed());
}

#[test]
fn layouts_fit_within_safe_bounds_across_aspect_ratios() {
    for &(w, h) in &[(800.0, 600.0), (1280.0, 720.0), (2560.0, 1080.0)] {
        let ll = LoginLayout::compute(w, h);
        let cl = CreateLayout::compute(w, h);
        let dl = DeleteLayout::compute(w, h);

        for c in [ll.card, cl.card, dl.card] {
            assert!(c.x >= 42.0 && c.y >= 48.0, "card too close to edge at {w}x{h}: {c:?}");
            assert!(
                c.x + c.w <= w - 42.0 && c.y + c.h <= h - 48.0,
                "card overflows at {w}x{h}: {c:?}"
            );
        }
        assert!(cl.btn_create.x + cl.btn_create.w < cl.btn_back.x);
        assert!(dl.btn_cancel.x + dl.btn_cancel.w < dl.btn_confirm_delete.x);
    }
}

#[test]
fn handle_key_consumes_only_control_keys_so_typing_reaches_handle_char() {
    let mut st = LoginState {
        username: "Ab".to_string(),
        mode: LoginMode::Login,
        focus: LoginField::Username,
        ..Default::default()
    };
    // Printable character keys must return false so app.rs calls handle_char()
    assert!(!st.handle_key(b'C' as u32, false, false));
    assert!(!st.handle_key(b'1' as u32, false, false));
    st.handle_char(b'c' as u32);
    assert_eq!(st.username, "Abc");

    // Control keys must return true and mutate state
    assert!(st.handle_key(0x08, false, false)); // VK_BACK
    assert_eq!(st.username, "Ab");
    assert!(st.handle_key(0x09, false, false)); // VK_TAB
    assert_eq!(st.focus, LoginField::Password);

    // Same contract in CreateCharacter & DeleteCharacter modes
    st.mode = LoginMode::CreateCharacter;
    assert!(!st.handle_key(b'Z' as u32, false, false));
    assert!(st.handle_key(0x25, false, false)); // VK_LEFT toggles class
    assert!(st.handle_key(0x09, false, false)); // VK_TAB

    st.mode = LoginMode::DeleteCharacter;
    assert!(!st.handle_key(b'Z' as u32, false, false));
    assert!(st.handle_key(0x1B, false, false)); // VK_ESCAPE returns to Login
    assert_eq!(st.mode, LoginMode::Login);
}
