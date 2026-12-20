//! Pure Rust logging helpers replacing `main.c`'s variadic `note`, `warn`, `fail`,
//! `paranoia`, `addline`, and `addlinesep`.

use std::ffi::{c_char, CStr, CString};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::dd_text::{dd_add_text, dd_text_init_done};

static ADD_LINE_SEP: AtomicBool = AtomicBool::new(false);

fn append_log_file(line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("moac.log") {
        let _ = writeln!(f, "{line}");
    }
}

pub fn addlinesep() {
    ADD_LINE_SEP.store(true, Ordering::Relaxed);
}

pub fn addline_str(msg: &str) {
    if ADD_LINE_SEP.swap(false, Ordering::Relaxed) {
        addline_str("-------------");
    }
    if dd_text_init_done() != 0 {
        if let Ok(cstr) = CString::new(msg) {
            dd_add_text(cstr.as_ptr() as *mut c_char);
        } else {
            let clean: String = msg.chars().filter(|&c| c != '\0').collect();
            if let Ok(cstr) = CString::new(clean) {
                dd_add_text(cstr.as_ptr() as *mut c_char);
            }
        }
    }
}

pub fn note_str(msg: &str) -> i32 {
    println!("NOTE: {msg}");
    0
}

pub fn warn_str(msg: &str) -> i32 {
    let line = format!("WARN: {msg}");
    println!("{line}");
    addline_str(&line);
    0
}

pub fn fail_str(msg: &str) -> i32 {
    let line = format!("FAIL: {msg}");
    append_log_file(&line);
    addline_str(&line);
    -1
}

pub fn paranoia_str(msg: &str) -> ! {
    let line = format!("PARANOIA EXIT in {msg}");
    append_log_file(&line);
    std::process::exit(-1);
}

#[no_mangle]
pub unsafe extern "C" fn rust_note_c(msg: *const c_char) -> i32 {
    if msg.is_null() {
        return note_str("");
    }
    note_str(&CStr::from_ptr(msg).to_string_lossy())
}

#[no_mangle]
pub unsafe extern "C" fn rust_warn_c(msg: *const c_char) -> i32 {
    if msg.is_null() {
        return warn_str("");
    }
    warn_str(&CStr::from_ptr(msg).to_string_lossy())
}

#[no_mangle]
pub unsafe extern "C" fn rust_fail_c(msg: *const c_char) -> i32 {
    if msg.is_null() {
        return fail_str("");
    }
    fail_str(&CStr::from_ptr(msg).to_string_lossy())
}

#[no_mangle]
pub unsafe extern "C" fn rust_paranoia_c(msg: *const c_char) -> ! {
    if msg.is_null() {
        paranoia_str("");
    }
    paranoia_str(&CStr::from_ptr(msg).to_string_lossy())
}

#[no_mangle]
pub unsafe extern "C" fn rust_addline_c(msg: *const c_char) {
    if msg.is_null() {
        return;
    }
    addline_str(&CStr::from_ptr(msg).to_string_lossy());
}

#[no_mangle]
pub extern "C" fn rust_addlinesep() {
    addlinesep();
}

/// Drop-in compatibility macros so ported modules can log formatted strings without C varargs.
#[macro_export]
macro_rules! log_note {
    ($($arg:tt)*) => {{
        $crate::log::note_str(&format!($($arg)*))
    }};
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {{
        $crate::log::warn_str(&format!($($arg)*))
    }};
}

#[macro_export]
macro_rules! log_fail {
    ($($arg:tt)*) => {{
        $crate::log::fail_str(&format!($($arg)*))
    }};
}

#[macro_export]
macro_rules! log_paranoia {
    ($($arg:tt)*) => {{
        $crate::log::paranoia_str(&format!($($arg)*))
    }};
}

#[macro_export]
macro_rules! log_addline {
    ($($arg:tt)*) => {{
        $crate::log::addline_str(&format!($($arg)*))
    }};
}
