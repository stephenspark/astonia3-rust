//! Pure Rust logging helpers replacing `main.c`'s variadic `note`, `warn`, `fail`,
//! `paranoia`, `addline`, and `addlinesep`.

use std::fs::OpenOptions;
use std::io::Write;

use crate::display::text::{dd_add_text_bytes, dd_text_init_done};

fn append_log_file(line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("moac.log") {
        let _ = writeln!(f, "{line}");
    }
}

pub fn addline_str(msg: &str) {
    if dd_text_init_done() != 0 {
        dd_add_text_bytes(msg.as_bytes());
    }
}

pub fn note_str(msg: &str) -> i32 {
    println!("NOTE: {msg}");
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

/// Drop-in compatibility macros so ported modules can log formatted strings without C varargs.
#[macro_export]
macro_rules! log_note {
    ($($arg:tt)*) => {{
        $crate::log::note_str(&format!($($arg)*))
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
