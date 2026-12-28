use super::*;

#[test]
fn parse_script_handles_all_supported_commands() {
    let steps = parse_script(
        "wait 250; move -8 4; zoom 1.25; say hello world; shot out.png; stats; alt 1; ctrl 0; trace 500; quit",
    );
    assert_eq!(steps.len(), 10);
    assert_eq!(steps[0], Step::Wait(250));
    assert_eq!(steps[1], Step::Move(-8, 4));
    assert_eq!(steps[2], Step::Zoom(1.25));
    assert_eq!(steps[3], Step::Say("hello world".to_string()));
    assert_eq!(steps[4], Step::Shot("out.png".to_string()));
    assert_eq!(steps[5], Step::Stats);
    assert_eq!(steps[6], Step::Alt(true));
    assert_eq!(steps[7], Step::Ctrl(false));
    assert_eq!(steps[8], Step::Trace(500));
    assert_eq!(steps[9], Step::Quit);
}

#[test]
fn parse_script_clamps_zoom_and_ignores_blanks_and_invalid() {
    let steps = parse_script(" ; ZOOM 0.1 ; WAIT nope ; move 5 ; zoom 9.9 ; ");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0], Step::Zoom(0.75));
    assert_eq!(steps[1], Step::Zoom(2.0));
}

#[test]
fn parse_script_is_case_insensitive_for_verbs_only() {
    let steps = parse_script("SaY Hi There; ShOt /tmp/MyShot.PNG");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0], Step::Say("Hi There".to_string()));
    assert_eq!(steps[1], Step::Shot("/tmp/MyShot.PNG".to_string()));
}

#[test]
fn parse_script_handles_reload_hd_and_hd_toggle() {
    let steps = parse_script("reload_hd; hd off; hd on; hd 0; hd 1");
    assert_eq!(steps.len(), 5);
    assert_eq!(steps[0], Step::ReloadHd);
    assert_eq!(steps[1], Step::Hd(false));
    assert_eq!(steps[2], Step::Hd(true));
    assert_eq!(steps[3], Step::Hd(false));
    assert_eq!(steps[4], Step::Hd(true));
}

#[test]
fn parse_script_handles_f12tab_cast_and_raise() {
    let steps = parse_script("f12tab 9; cast FireBall 2 -1; cast bless; raise 10");
    assert_eq!(steps.len(), 4);
    assert_eq!(steps[0], Step::F12Tab(3));
    assert_eq!(steps[1], Step::Cast("fireball".to_string(), 2, -1));
    assert_eq!(steps[2], Step::Cast("bless".to_string(), 0, 0));
    assert_eq!(steps[3], Step::Raise(10));
}

#[test]
fn parse_script_handles_interaction_verbs() {
    let steps = parse_script(
        "attack 120 84; take 121 85; use 122 86; give 123 87; inv_use 30; swap 31; getquestlog",
    );
    assert_eq!(steps.len(), 7);
    assert_eq!(steps[0], Step::Attack(120, 84));
    assert_eq!(steps[1], Step::Take(121, 85));
    assert_eq!(steps[2], Step::Use(122, 86));
    assert_eq!(steps[3], Step::Give(123, 87));
    assert_eq!(steps[4], Step::InvUse(30));
    assert_eq!(steps[5], Step::Swap(31));
    assert_eq!(steps[6], Step::GetQuestLog);
}

#[test]
fn parse_script_handles_ui_input_verbs() {
    let steps = parse_script(
        "shift 1; mouse 100 200; click 300 400; rclick 310 410; ldown 10 20; lup 30 40; rdown 50 60; rup 70 80; drag 100 200 150 260; wheel 500 300 -120; key esc; key f12; key i; type hello world; resize 1024 768",
    );
    assert_eq!(steps.len(), 15);
    assert_eq!(steps[0], Step::Shift(true));
    assert_eq!(steps[1], Step::Mouse(100, 200));
    assert_eq!(steps[2], Step::Click(300, 400));
    assert_eq!(steps[3], Step::RClick(310, 410));
    assert_eq!(steps[4], Step::LDown(10, 20));
    assert_eq!(steps[5], Step::LUp(30, 40));
    assert_eq!(steps[6], Step::RDown(50, 60));
    assert_eq!(steps[7], Step::RUp(70, 80));
    assert_eq!(steps[8], Step::Drag(100, 200, 150, 260));
    assert_eq!(steps[9], Step::Wheel(500, 300, -120));
    assert_eq!(steps[10], Step::Key(VK_ESCAPE));
    assert_eq!(steps[11], Step::Key(VK_F12));
    assert_eq!(steps[12], Step::Key(b'I' as i32));
    assert_eq!(steps[13], Step::TypeText("hello world".to_string()));
    assert_eq!(steps[14], Step::Resize(1024, 768));
}

#[test]
fn json_escape_and_state_snapshot_format() {
    assert_eq!(json_escape("a\"b\\c\nd\x01"), "a\\\"b\\\\c\\nd\\u0001");
    let snap = build_state_json();
    assert!(snap.starts_with('{') && snap.ends_with('}'));
    for key in [
        "\"in_game\":",
        "\"x\":",
        "\"y\":",
        "\"hd_enabled\":",
        "\"hd_hits\":",
        "\"hd_pending\":",
        "\"pak_fallbacks\":[",
        "\"view\":",
        "\"ui\":",
        "\"drawer_rects\":",
        "\"hp\":",
        "\"mana\":",
        "\"citem\":",
        "\"inventory\":[",
        "\"questlog\":[",
        "\"visible_chars\":[",
        "\"visible_items\":[",
        "\"chat\":[",
    ] {
        assert!(snap.contains(key), "missing key {key} in {snap}");
    }
}

#[test]
fn control_channel_serves_state_and_queues_commands() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();

    let mut st = AutoTestState::new();
    st.listener = Some(listener);

    let mut client = TcpStream::connect(addr).unwrap();
    client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    writeln!(client, "ping\nstate\nattack 10 20; inv_use 30").unwrap();
    client.flush().unwrap();

    let mut buf = [0u8; 4096];
    let mut got = String::new();
    for _ in 0..20 {
        poll_control_channel(&mut st);
        if let Ok(n) = client.read(&mut buf)
            && n > 0
        {
            got.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        if got.lines().count() >= 3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), 3, "expected 3 replies, got: {got:?}");
    assert_eq!(lines[0], "{\"ok\":true,\"pong\":true}");
    assert!(lines[1].contains("\"questlog\":["));
    assert_eq!(lines[2], "{\"ok\":true,\"queued\":2}");
    assert_eq!(st.steps.pop_front(), Some(Step::Attack(10, 20)));
    assert_eq!(st.steps.pop_front(), Some(Step::InvUse(30)));
}
