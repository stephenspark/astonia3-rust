use super::*;

fn ensure_text_buf() {
    TEXT_STATE.with_borrow_mut(|ts| {
        if ts.text_vec.is_empty() {
            ts.text_vec.resize(MAXTEXTLINES * MAXTEXTLETTERS, CLetter { c: 0, color: 0, link: 0 });
        } else {
            ts.text_vec.fill(CLetter { c: 0, color: 0, link: 0 });
        }
        ts.textnextline = 0;
        ts.textdisplayline = 0;
        ts.textdisplay_dy = 10;
        ts.textfont = ptr::null_mut();
    });
}

fn read_line(line_idx: usize) -> Vec<CLetter> {
    TEXT_STATE.with_borrow(|ts| {
        let mut out = Vec::new();
        let base = line_idx * MAXTEXTLETTERS;
        for i in 0..MAXTEXTLETTERS {
            let ch = ts.text_vec[base + i];
            if ch.c == 0 {
                break;
            }
            out.push(ch);
        }
        out
    })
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

#[test]
fn dd_sync_window_includes_newest_line_after_scroll() {
    ensure_text_buf();
    for i in 1..=16 {
        dd_add_text_bytes(format!("Line {i}").as_bytes());
    }
    TEXT_STATE.with_borrow(|ts| {
        let disp_lines = (TEXTDISPLAY_SY / ts.textdisplay_dy.max(1)).max(1);
        let newest = (ts.textnextline + (MAXTEXTLINES as i32) - 1) % (MAXTEXTLINES as i32);
        let start = ts.textdisplayline;
        let in_window = (0..disp_lines).any(|off| (start + off) % (MAXTEXTLINES as i32) == newest);
        assert!(in_window, "newest line {newest} not inside window {start}..+{disp_lines}");
    });
}

#[test]
fn recent_chat_lines_returns_chronological_text_and_colors() {
    ensure_text_buf();
    dd_add_text_bytes(b"\xB0c2Quest started!");
    dd_add_text_bytes(b"\xB0c3Warning: \xB0c0Low HP");
    let lines = recent_chat_lines(5);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].0, "Quest started!");
    assert_eq!(lines[0].1, vec![2]);
    assert_eq!(lines[1].0, "Warning: Low HP");
    assert_eq!(lines[1].1, vec![3, 0]);
}

#[test]
fn dd_clear_text_preserves_textdisplay_dy_for_autoscroll() {
    ensure_text_buf();
    dd_clear_text();
    let dy = TEXT_STATE.with_borrow(|ts| ts.textdisplay_dy);
    assert!(dy >= 10, "dd_clear_text must preserve textdisplay_dy >= 10, got {dy}");
    for i in 1..=32 {
        dd_add_text_bytes(format!("Chat line {i}").as_bytes());
    }
    TEXT_STATE.with_borrow(|ts| {
        assert!(ts.textdisplayline > 0, "chat window must auto-scroll past line 24");
    });
}
