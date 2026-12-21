use super::*;

fn ensure_text_buf() {
    unsafe {
        if TEXT_STATE.text.is_null() {
            let tv = &mut *(&raw mut TEXT_STATE.text_vec);
            tv.resize(MAXTEXTLINES * MAXTEXTLETTERS, CLetter { c: 0, color: 0, link: 0 });
            TEXT_STATE.text = tv.as_mut_ptr();
        }
        TEXT_STATE.textnextline = 0;
        TEXT_STATE.textdisplayline = 0;
        TEXT_STATE.textdisplay_dy = 10;
        TEXT_STATE.textfont = ptr::null_mut();
        ptr::write_bytes(TEXT_STATE.text, 0, MAXTEXTLINES * MAXTEXTLETTERS);
    }
}

fn read_line(line_idx: usize) -> Vec<CLetter> {
    unsafe {
        let mut out = Vec::new();
        let base = line_idx * MAXTEXTLETTERS;
        for i in 0..MAXTEXTLETTERS {
            let ch = *TEXT_STATE.text.add(base + i);
            if ch.c == 0 {
                break;
            }
            out.push(ch);
        }
        out
    }
}

#[test]
fn dd_add_text_bytes_parses_latin1_color_escapes() {
    ensure_text_buf();
    // "\xB0c1Now \xB0c3entering \xB0c0Cameron."
    let msg = b"\xB0c1Now \xB0c3entering \xB0c0Cameron.";
    dd_add_text_bytes(msg);

    let line = read_line(0);
    let rendered: String = line.iter().map(|l| l.c as u8 as char).collect();
    assert_eq!(rendered, "Now entering Cameron.");
    assert!(!rendered.contains("c1"));
    assert!(!rendered.contains("c3"));
    assert!(!rendered.contains("c0"));

    assert_eq!(line[0].color, 1); // 'N'
    assert_eq!(line[4].color, 3); // 'e' in "entering"
    assert_eq!(line[13].color, 0); // 'C' in "Cameron."
}

#[test]
fn dd_add_text_bytes_sets_and_clears_link_flags() {
    ensure_text_buf();
    let msg = b"\xB0c4click \xB0c18plain";
    dd_add_text_bytes(msg);

    let line = read_line(0);
    let rendered: String = line.iter().map(|l| l.c as u8 as char).collect();
    assert_eq!(rendered, "click plain");
    assert_eq!(line[0].color, 4);
    assert_eq!(line[0].link, 1);
    assert_eq!(line[6].link, 0);
}

#[test]
fn dd_add_text_bytes_stops_at_embedded_nul() {
    ensure_text_buf();
    dd_add_text_bytes(b"Hello\0World");
    let line = read_line(0);
    let rendered: String = line.iter().map(|l| l.c as u8 as char).collect();
    assert_eq!(rendered, "Hello");
}
