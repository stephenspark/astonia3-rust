//! Cross-platform window, input, modifier, cursor, and display-refresh bridge powered by `winit`.

use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

use winit::dpi::LogicalSize;
use winit::keyboard::KeyCode;
use winit::window::{CursorIcon, Fullscreen, Window};

pub const VK_BACK: i32 = 0x08;
pub const VK_TAB: i32 = 0x09;
pub const VK_RETURN: i32 = 0x0D;
pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const VK_MENU: i32 = 0x12;
pub const VK_ESCAPE: i32 = 0x1B;
pub const VK_SPACE: i32 = 0x20;
pub const VK_PRIOR: i32 = 0x21;
pub const VK_NEXT: i32 = 0x22;
pub const VK_END: i32 = 0x23;
pub const VK_HOME: i32 = 0x24;
pub const VK_LEFT: i32 = 0x25;
pub const VK_UP: i32 = 0x26;
pub const VK_RIGHT: i32 = 0x27;
pub const VK_DOWN: i32 = 0x28;
pub const VK_INSERT: i32 = 0x2D;
pub const VK_DELETE: i32 = 0x2E;
pub const VK_NUMPAD0: i32 = 0x60;
pub const VK_NUMPAD9: i32 = 0x69;
pub const VK_ADD: i32 = 0x6B;
pub const VK_SUBTRACT: i32 = 0x6D;
pub const VK_F1: i32 = 0x70;
pub const VK_F2: i32 = 0x71;
pub const VK_F3: i32 = 0x72;
pub const VK_F4: i32 = 0x73;
pub const VK_F5: i32 = 0x74;
pub const VK_F6: i32 = 0x75;
pub const VK_F7: i32 = 0x76;
pub const VK_F8: i32 = 0x77;
pub const VK_F9: i32 = 0x78;
pub const VK_F10: i32 = 0x79;
pub const VK_F11: i32 = 0x7A;
pub const VK_F12: i32 = 0x7B;
pub const VK_OEM_PLUS: i32 = 0xBB;
pub const VK_OEM_MINUS: i32 = 0xBD;
pub const VK_OEM_4: i32 = 0xDB;
pub const VK_OEM_6: i32 = 0xDD;

struct PlatformState {
    window: Option<Arc<Window>>,
    shift: bool,
    ctrl: bool,
    alt: bool,
    focused: bool,
    cursor_x: i32,
    cursor_y: i32,
    fullscreen: bool,
    last_title: String,
    last_cursor: Option<CursorIcon>,
    cached_frame_ms: f64,
}

impl Default for PlatformState {
    fn default() -> Self {
        Self {
            window: None,
            shift: false,
            ctrl: false,
            alt: false,
            focused: true,
            cursor_x: 0,
            cursor_y: 0,
            fullscreen: false,
            last_title: String::new(),
            last_cursor: None,
            cached_frame_ms: 0.0,
        }
    }
}

static STATE: OnceLock<Mutex<PlatformState>> = OnceLock::new();

fn state() -> &'static Mutex<PlatformState> {
    STATE.get_or_init(|| Mutex::new(PlatformState::default()))
}

pub fn set_window(window: Arc<Window>, initial_fullscreen: bool) {
    let hz = window
        .current_monitor()
        .and_then(|m| m.refresh_rate_millihertz())
        .map(|mhz| (mhz as f64 / 1000.0).clamp(60.0, 360.0))
        .unwrap_or(120.0);
    if let Ok(mut st) = state().lock() {
        st.window = Some(window);
        st.fullscreen = initial_fullscreen;
        st.focused = true;
        st.cached_frame_ms = 1000.0 / hz;
        st.last_cursor = None;
    }
}

pub fn clear_window() {
    if let Ok(mut st) = state().lock() {
        st.window = None;
        st.last_cursor = None;
    }
}

pub fn has_window() -> bool {
    state()
        .lock()
        .map(|st| st.window.is_some())
        .unwrap_or(false)
}

pub fn window_arc() -> Option<Arc<Window>> {
    state().lock().ok().and_then(|st| st.window.clone())
}

pub fn inner_size() -> (i32, i32) {
    if let Some(win) = window_arc() {
        let s = win.inner_size();
        return (s.width as i32, s.height as i32);
    }
    (0, 0)
}

pub fn set_inner_size(width: i32, height: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    if let Some(win) = window_arc() {
        let _ = win.request_inner_size(LogicalSize::new(width as f64, height as f64));
    }
}

pub fn set_title(title: &str) {
    let win = {
        let Ok(mut st) = state().lock() else {
            return;
        };
        if st.last_title == title {
            return;
        }
        st.last_title.clear();
        st.last_title.push_str(title);
        st.window.clone()
    };
    if let Some(w) = win {
        w.set_title(title);
    }
}

pub fn set_fullscreen(enable: bool) {
    let win = {
        let Ok(mut st) = state().lock() else {
            return;
        };
        st.fullscreen = enable;
        st.window.clone()
    };
    if let Some(w) = win {
        w.set_fullscreen(if enable {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        });
    }
}

pub fn set_cursor_icon(icon: CursorIcon) {
    let win = {
        let Ok(mut st) = state().lock() else {
            return;
        };
        if st.last_cursor == Some(icon) {
            return;
        }
        st.last_cursor = Some(icon);
        st.window.clone()
    };
    if let Some(w) = win {
        w.set_cursor(icon);
    }
}

pub fn set_cursor_visible(visible: bool) {
    if let Some(win) = window_arc() {
        win.set_cursor_visible(visible);
    }
}

pub fn set_cursor_position_px(x: i32, y: i32) {
    if let Some(win) = window_arc() {
        let _ = win.set_cursor_position(winit::dpi::PhysicalPosition::new(x as f64, y as f64));
    }
    set_cursor_pos(x, y);
}

pub fn set_modifiers(shift: bool, ctrl: bool, alt: bool) {
    if let Ok(mut st) = state().lock() {
        st.shift = shift;
        st.ctrl = ctrl;
        st.alt = alt;
    }
}

pub fn shift_down() -> bool {
    state().lock().map(|st| st.shift).unwrap_or(false)
}

pub fn ctrl_down() -> bool {
    state().lock().map(|st| st.ctrl).unwrap_or(false)
}

pub fn alt_down() -> bool {
    state().lock().map(|st| st.alt).unwrap_or(false)
}

pub fn set_focused(focused: bool) {
    if let Ok(mut st) = state().lock() {
        st.focused = focused;
        if !focused {
            st.shift = false;
            st.ctrl = false;
            st.alt = false;
        }
    }
}

pub fn is_focused() -> bool {
    state().lock().map(|st| st.focused).unwrap_or(true)
}

pub fn set_cursor_pos(x: i32, y: i32) {
    if let Ok(mut st) = state().lock() {
        st.cursor_x = x;
        st.cursor_y = y;
    }
}

pub fn cursor_pos() -> (i32, i32) {
    state()
        .lock()
        .map(|st| (st.cursor_x, st.cursor_y))
        .unwrap_or((0, 0))
}

pub fn refresh_frame_ms() -> f64 {
    state()
        .lock()
        .map(|st| {
            if st.cached_frame_ms > 0.0 {
                st.cached_frame_ms
            } else {
                1000.0 / 120.0
            }
        })
        .unwrap_or(1000.0 / 120.0)
}

#[cfg(windows)]
pub fn raw_hwnd_ptr() -> *mut c_void {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Some(win) = window_arc() {
        if let Ok(h) = win.window_handle() {
            if let RawWindowHandle::Win32(w) = h.as_raw() {
                return w.hwnd.get() as *mut c_void;
            }
        }
    }
    std::ptr::null_mut()
}

#[cfg(not(windows))]
pub fn raw_hwnd_ptr() -> *mut c_void {
    std::ptr::null_mut()
}

/// Maps physical `winit::keyboard::KeyCode` values to the legacy Win32 `VK_*` integer codes
/// expected by the existing login screen, hotkey table, and chat editor.
pub fn keycode_to_vk(key: KeyCode) -> Option<i32> {
    let vk = match key {
        KeyCode::Backspace => VK_BACK,
        KeyCode::Tab => VK_TAB,
        KeyCode::Enter | KeyCode::NumpadEnter => VK_RETURN,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => VK_SHIFT,
        KeyCode::ControlLeft | KeyCode::ControlRight => VK_CONTROL,
        KeyCode::AltLeft | KeyCode::AltRight => VK_MENU,
        KeyCode::Escape => VK_ESCAPE,
        KeyCode::Space => VK_SPACE,
        KeyCode::PageUp => VK_PRIOR,
        KeyCode::PageDown => VK_NEXT,
        KeyCode::End => VK_END,
        KeyCode::Home => VK_HOME,
        KeyCode::ArrowLeft => VK_LEFT,
        KeyCode::ArrowUp => VK_UP,
        KeyCode::ArrowRight => VK_RIGHT,
        KeyCode::ArrowDown => VK_DOWN,
        KeyCode::Insert => VK_INSERT,
        KeyCode::Delete => VK_DELETE,
        KeyCode::Digit0 => b'0' as i32,
        KeyCode::Digit1 => b'1' as i32,
        KeyCode::Digit2 => b'2' as i32,
        KeyCode::Digit3 => b'3' as i32,
        KeyCode::Digit4 => b'4' as i32,
        KeyCode::Digit5 => b'5' as i32,
        KeyCode::Digit6 => b'6' as i32,
        KeyCode::Digit7 => b'7' as i32,
        KeyCode::Digit8 => b'8' as i32,
        KeyCode::Digit9 => b'9' as i32,
        KeyCode::KeyA => b'A' as i32,
        KeyCode::KeyB => b'B' as i32,
        KeyCode::KeyC => b'C' as i32,
        KeyCode::KeyD => b'D' as i32,
        KeyCode::KeyE => b'E' as i32,
        KeyCode::KeyF => b'F' as i32,
        KeyCode::KeyG => b'G' as i32,
        KeyCode::KeyH => b'H' as i32,
        KeyCode::KeyI => b'I' as i32,
        KeyCode::KeyJ => b'J' as i32,
        KeyCode::KeyK => b'K' as i32,
        KeyCode::KeyL => b'L' as i32,
        KeyCode::KeyM => b'M' as i32,
        KeyCode::KeyN => b'N' as i32,
        KeyCode::KeyO => b'O' as i32,
        KeyCode::KeyP => b'P' as i32,
        KeyCode::KeyQ => b'Q' as i32,
        KeyCode::KeyR => b'R' as i32,
        KeyCode::KeyS => b'S' as i32,
        KeyCode::KeyT => b'T' as i32,
        KeyCode::KeyU => b'U' as i32,
        KeyCode::KeyV => b'V' as i32,
        KeyCode::KeyW => b'W' as i32,
        KeyCode::KeyX => b'X' as i32,
        KeyCode::KeyY => b'Y' as i32,
        KeyCode::KeyZ => b'Z' as i32,
        KeyCode::Numpad0 => VK_NUMPAD0,
        KeyCode::Numpad1 => VK_NUMPAD0 + 1,
        KeyCode::Numpad2 => VK_NUMPAD0 + 2,
        KeyCode::Numpad3 => VK_NUMPAD0 + 3,
        KeyCode::Numpad4 => VK_NUMPAD0 + 4,
        KeyCode::Numpad5 => VK_NUMPAD0 + 5,
        KeyCode::Numpad6 => VK_NUMPAD0 + 6,
        KeyCode::Numpad7 => VK_NUMPAD0 + 7,
        KeyCode::Numpad8 => VK_NUMPAD0 + 8,
        KeyCode::Numpad9 => VK_NUMPAD0 + 9,
        KeyCode::NumpadAdd => VK_ADD,
        KeyCode::NumpadSubtract => VK_SUBTRACT,
        KeyCode::Equal => VK_OEM_PLUS,
        KeyCode::Minus => VK_OEM_MINUS,
        KeyCode::BracketLeft => VK_OEM_4,
        KeyCode::BracketRight => VK_OEM_6,
        KeyCode::F1 => VK_F1,
        KeyCode::F2 => VK_F2,
        KeyCode::F3 => VK_F3,
        KeyCode::F4 => VK_F4,
        KeyCode::F5 => VK_F5,
        KeyCode::F6 => VK_F6,
        KeyCode::F7 => VK_F7,
        KeyCode::F8 => VK_F8,
        KeyCode::F9 => VK_F9,
        KeyCode::F10 => VK_F10,
        KeyCode::F11 => VK_F11,
        KeyCode::F12 => VK_F12,
        _ => return None,
    };
    Some(vk)
}

#[cfg(test)]
#[path = "platform_tests.rs"]
mod tests;
