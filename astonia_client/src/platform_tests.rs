use super::*;

#[test]
fn keycode_to_vk_maps_letters_digits_and_function_keys() {
    assert_eq!(keycode_to_vk(KeyCode::KeyA), Some(b'A' as i32));
    assert_eq!(keycode_to_vk(KeyCode::KeyZ), Some(b'Z' as i32));
    assert_eq!(keycode_to_vk(KeyCode::Digit0), Some(b'0' as i32));
    assert_eq!(keycode_to_vk(KeyCode::Digit9), Some(b'9' as i32));
    assert_eq!(keycode_to_vk(KeyCode::F1), Some(VK_F1));
    assert_eq!(keycode_to_vk(KeyCode::F12), Some(VK_F12));
    assert_eq!(keycode_to_vk(KeyCode::Numpad0), Some(VK_NUMPAD0));
    assert_eq!(keycode_to_vk(KeyCode::Numpad9), Some(VK_NUMPAD9));
    assert_eq!(keycode_to_vk(KeyCode::Enter), Some(VK_RETURN));
    assert_eq!(keycode_to_vk(KeyCode::NumpadEnter), Some(VK_RETURN));
    assert_eq!(keycode_to_vk(KeyCode::Escape), Some(VK_ESCAPE));
    assert_eq!(keycode_to_vk(KeyCode::Tab), Some(VK_TAB));
    assert_eq!(keycode_to_vk(KeyCode::Space), Some(VK_SPACE));
    assert_eq!(keycode_to_vk(KeyCode::Equal), Some(VK_OEM_PLUS));
    assert_eq!(keycode_to_vk(KeyCode::Minus), Some(VK_OEM_MINUS));
    assert_eq!(keycode_to_vk(KeyCode::BracketLeft), Some(VK_OEM_4));
    assert_eq!(keycode_to_vk(KeyCode::BracketRight), Some(VK_OEM_6));
    assert_eq!(keycode_to_vk(KeyCode::PageUp), Some(VK_PRIOR));
    assert_eq!(keycode_to_vk(KeyCode::PageDown), Some(VK_NEXT));
    assert_eq!(keycode_to_vk(KeyCode::ShiftLeft), Some(VK_SHIFT));
    assert_eq!(keycode_to_vk(KeyCode::ControlRight), Some(VK_CONTROL));
    assert_eq!(keycode_to_vk(KeyCode::AltLeft), Some(VK_MENU));
    assert_eq!(keycode_to_vk(KeyCode::CapsLock), None);
}

#[test]
fn unfocus_clears_held_modifiers() {
    set_focused(true);
    set_modifiers(true, true, true);
    assert!(shift_down());
    assert!(ctrl_down());
    assert!(alt_down());

    set_focused(false);
    assert!(!is_focused());
    assert!(!shift_down());
    assert!(!ctrl_down());
    assert!(!alt_down());

    set_focused(true);
    assert!(is_focused());
}

#[test]
fn cursor_position_and_refresh_ms_behave_sensibly() {
    set_cursor_pos(640, 360);
    assert_eq!(cursor_pos(), (640, 360));

    let ms = refresh_frame_ms();
    assert!(ms > 0.0 && ms <= 1000.0 / 60.0 + 0.01);
}

#[test]
fn embedded_icon_and_cursors_decode_cleanly() {
    assert!(load_app_icon().is_some());
    for (bytes, label) in [
        (
            include_bytes!("../../Astonia_3_Client/moac/res/cursor_default.png").as_slice(),
            "default",
        ),
        (include_bytes!("../../Astonia_3_Client/moac/res/cursor_attack.png").as_slice(), "attack"),
        (include_bytes!("../../Astonia_3_Client/moac/res/cursor_spell.png").as_slice(), "spell"),
    ] {
        let (w, h, rgba) =
            decode_png_rgba(bytes).unwrap_or_else(|| panic!("{label} cursor failed to decode"));
        assert_eq!((w, h), (40, 40), "{label} cursor size");
        assert_eq!(rgba.len(), (w * h * 4) as usize);
    }
}
