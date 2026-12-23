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
fn parse_script_handles_f12tab_cast_and_raise() {
    let steps = parse_script("f12tab 9; cast FireBall 2 -1; cast bless; raise 10");
    assert_eq!(steps.len(), 4);
    assert_eq!(steps[0], Step::F12Tab(3));
    assert_eq!(steps[1], Step::Cast("fireball".to_string(), 2, -1));
    assert_eq!(steps[2], Step::Cast("bless".to_string(), 0, 0));
    assert_eq!(steps[3], Step::Raise(10));
}
