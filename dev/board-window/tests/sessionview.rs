use crate::common;
use common::{drawn_from, picture, saved, settle, texts_and_dots, H, WIDE};
use eframe::egui::{self, vec2};
use egui_kittest::kittest::Queryable;
use prw_dev::sessionview::{follow, Target, View};
use prw_dev::Board;
use prw_dev::Error;
use prw_ui::theme::SPRING_NIGHT;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn call(id: &str, name: &str, input: &Value) -> Value {
    json!({"type": "assistant", "timestamp": "2026-11-05T10:00:00Z", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}})
}

fn answer(id: &str, text: &str, error: bool) -> Value {
    json!({"type": "user", "timestamp": "2026-11-05T10:00:01Z", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": text, "is_error": error}]}})
}

fn words(text: &str) -> Value {
    json!({"type": "assistant", "timestamp": "2026-11-05T10:00:00Z", "message": {"content": [{"type": "text", "text": text}]}})
}

fn showing(view: View) -> H {
    let mut board = Board::new(saved());
    board.session = Some(view);
    drawn_from(board, WIDE)
}

fn until(h: &mut H, done: impl Fn(&H) -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !done(h) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
        settle(h);
    }
}

fn temp(name: &str) -> PathBuf {
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_long_command_row_is_one_line() {
    let command = format!("cd /w && {}", "x".repeat(1000));
    let h = showing(View::from_entries(
        "SESSIONS",
        "build",
        &[call("t1", "Bash", &json!({"command": command}))],
    ));
    let head = h.get_by_label_contains("xxxxxxxxxx");
    assert!(head.rect().height() <= 22.0, "{:?}", head.rect());
    assert!(
        h.query_by_label_contains("cd /w").is_none(),
        "the folder is dropped from the headline"
    );
}

#[test]
fn a_cut_result_opens_whole_on_a_click() {
    let text: Vec<String> = (1..=400).map(|i| format!("out {i}")).collect();
    let steps = [
        call(
            "t1",
            "Bash",
            &json!({"command": "make", "description": "Build it"}),
        ),
        answer("t1", &text.join("\n"), false),
    ];
    let mut h = showing(View::from_entries("SESSIONS", "build", &steps));
    assert!(h.query_by_label("out 3").is_some());
    assert!(h.query_by_label("out 4").is_none(), "three lines show");
    h.get_by_label("fold step 1").click_accesskit();
    settle(&mut h);
    assert!(
        h.query_by_label("out 400").is_some(),
        "the whole result shows"
    );
}

#[test]
fn an_error_row_is_red() {
    let steps = [
        call("t1", "Bash", &json!({"command": "false"})),
        answer("t1", "boom happened", true),
    ];
    let h = showing(View::from_entries("SESSIONS", "build", &steps));
    let (texts, _) = texts_and_dots(&h);
    let line = texts
        .iter()
        .find(|t| t.words == "boom happened")
        .expect("the result line is drawn");
    assert_eq!(line.colour, SPRING_NIGHT.red);
}

#[test]
fn an_ended_session_opens_by_its_sid() {
    let claude = temp("ended");
    fs::create_dir_all(claude.join("projects/x")).unwrap();
    fs::write(
        claude.join("projects/x/sid-1.jsonl"),
        format!("{}\n", words("hello from claude")),
    )
    .unwrap();
    let target = Target {
        pid: String::new(),
        sid: "sid-1".into(),
        label: "build".into(),
        agy: false,
        live: PathBuf::new(),
    };
    let mut h = showing(View::open(&claude, "SESSIONS", target, Arc::default()));
    until(&mut h, |h| {
        h.query_by_label("Session · build · ended").is_some()
    });
    assert!(h.query_by_label("hello from claude").is_some());
    assert!(h.query_by_label("Session · build · ended").is_some());
}

#[test]
fn a_session_with_no_transcript_says_so() {
    let claude = temp("none");
    let target = Target {
        pid: "2147483000".into(),
        sid: String::new(),
        label: "build".into(),
        agy: false,
        live: PathBuf::new(),
    };
    let mut h = showing(View::open(&claude, "SESSIONS", target, Arc::default()));
    until(&mut h, |h| {
        h.query_by_label_contains("No transcript").is_some()
    });
    assert!(h
        .query_by_label_contains("No transcript for this session")
        .is_some());
}

#[test]
fn a_line_cut_mid_write_is_read_once() {
    let path = temp("follow").join("log.jsonl");
    let (first, second) = (
        words("first words").to_string(),
        words("second words").to_string(),
    );
    let cut = second.len() / 2;
    fs::write(&path, format!("{first}\n{}", &second[..cut])).unwrap();
    let (mut waits, mut got) = (0, Vec::<String>::new());
    let ended = follow(
        &path,
        || false,
        &mut |e: Value| {
            got.push(
                e["message"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .to_string(),
            );
            true
        },
        &mut || {
            waits += 1;
            if waits == 1 {
                fs::write(&path, format!("{first}\n{second}\n")).unwrap();
            }
            true
        },
        3.0,
    );
    assert_eq!(got, ["first words", "second words"]);
    assert!(ended);
}

#[test]
fn a_stop_from_the_card_ends_the_follow() {
    let path = temp("stop").join("log.jsonl");
    fs::write(&path, format!("{}\n{}\n", words("one"), words("two"))).unwrap();
    let mut seen = 0;
    let mut once = |_: Value| {
        seen += 1;
        false
    };
    assert!(!follow(&path, || true, &mut once, &mut || true, 3.0));
    assert_eq!(seen, 1, "it stops at the first entry");
    assert!(
        !follow(&path, || true, &mut |_| true, &mut || false, 3.0),
        "a wait that fails ends it too"
    );
}

fn long_session() -> H {
    let steps: Vec<Value> = (1..=40)
        .map(|i| {
            call(
                &format!("t{i}"),
                "Bash",
                &json!({"command": format!("echo {i}")}),
            )
        })
        .collect();
    let mut h = showing(View::from_entries("SESSIONS", "build", &steps));
    h.set_size(vec2(WIDE, 700.0));
    settle(&mut h);
    settle(&mut h);
    h
}

fn steps_high(h: &H) -> f32 {
    let title = h.get_by_value("Session · build · running").rect();
    h.get_by_label("Session height").rect().min.y - title.max.y
}

fn drag_grip(h: &mut H, by: f32) {
    h.get_by_label("Session height").scroll_to_me();
    settle(h);
    let from = h.get_by_label("Session height").rect().center();
    h.hover_at(from);
    settle(h);
    h.drag_at(from);
    settle(h);
    h.hover_at(from + vec2(0.0, by));
    settle(h);
    h.drop_at(from + vec2(0.0, by));
    settle(h);
}

#[test]
fn the_steps_area_is_55_percent_of_the_window_high_at_first() {
    let mut h = long_session();
    h.get_by_value("Session · build · running").scroll_to_me();
    settle(&mut h);
    picture(&mut h, "session-view-open", None);
    let high = steps_high(&h);
    assert!(
        (0.55 * 700.0..=0.55 * 700.0 + 40.0).contains(&high),
        "the steps area is {high} high, not 385"
    );
    assert_eq!(
        h.state().session_high,
        None,
        "an untouched height is not kept"
    );
}

#[test]
fn a_short_session_stays_short() {
    let h = showing(View::from_entries(
        "SESSIONS",
        "build",
        &[words("only this")],
    ));
    let title = h.get_by_value("Session · build · running").rect();
    let grip = h.get_by_label("Session height").rect();
    assert!(
        grip.min.y - title.max.y < 100.0,
        "one step makes an area {} high",
        grip.min.y - title.max.y
    );
}

#[test]
fn dragging_the_grip_changes_the_height_and_stops_at_both_ends() {
    let mut h = long_session();
    let before = steps_high(&h);
    drag_grip(&mut h, 100.0);
    assert!(
        (steps_high(&h) - before - 100.0).abs() <= 1.0,
        "{} after a drag of 100, was {before}",
        steps_high(&h)
    );
    assert_eq!(
        h.state().session_high.map(f32::round),
        Some(485.0),
        "385 and the drag"
    );
    drag_grip(&mut h, 600.0);
    assert_eq!(
        h.state().session_high,
        Some(580.0),
        "the window high less 120 is the most"
    );
    drag_grip(&mut h, -900.0);
    assert_eq!(h.state().session_high, Some(96.0), "96 is the least");
}

#[test]
fn the_grip_has_the_resize_cursor_while_the_pointer_is_on_it() {
    let mut h = long_session();
    h.hover_at(h.get_by_label("Session height").rect().center());
    settle(&mut h);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeRow
    );
}

#[test]
fn both_close_buttons_are_bare_22_squares() {
    let mut board = Board::new(saved());
    board.session = Some(View::from_entries("SESSIONS", "build", &[words("hello")]));
    board.suite = Some(Err(Error::Unread("gone".into())));
    let mut h = drawn_from(board, WIDE);
    for name in ["Close", "Close log"] {
        let r = h.get_by_label(name).rect();
        assert!(
            (r.width() - 22.0).abs() <= 0.5 && (r.height() - 22.0).abs() <= 0.5,
            "{name} is {:?}",
            r.size()
        );
    }
    h.get_by_label("Close").click_accesskit();
    settle(&mut h);
    assert!(
        h.state().session.is_none() && h.state().presses.iter().any(|p| p == "Close session"),
        "{:?}",
        h.state().presses
    );
    assert!(h.query_by_label("Session height").is_none());
}

fn board_at(h: &H) -> f32 {
    h.get_by_label("Session height").rect().min.y
}

fn steps_at(h: &H) -> f32 {
    h.get_all_by_value("echo 40")
        .next()
        .map_or(f32::MAX, |n| n.rect().min.y)
}

fn pointer_in_steps(h: &mut H) -> egui::Pos2 {
    let title = h.get_by_value("Session · build · running").rect();
    let at = egui::pos2(title.center().x, title.max.y + 60.0);
    h.hover_at(at);
    settle(h);
    at
}

fn wheel(h: &mut H, by: f32) {
    pointer_in_steps(h);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..12 {
        settle(h);
    }
}

fn click_steps(h: &mut H) {
    let at = pointer_in_steps(h);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(h);
}

#[test]
fn a_click_in_the_steps_selects_the_view_and_shows_its_border() {
    let mut h = long_session();
    assert_eq!(h.state().selected, None);
    click_steps(&mut h);
    assert_eq!(h.state().selected.as_deref(), Some("SESSION"));
    picture(&mut h, "session-view-selected", None);
}

#[test]
fn selected_the_wheel_moves_the_steps_and_not_the_devboard() {
    let mut h = long_session();
    click_steps(&mut h);
    let (steps, board) = (steps_at(&h), board_at(&h));
    wheel(&mut h, 60.0);
    assert!(
        steps_at(&h) > steps + 40.0,
        "the steps moved {} to {}",
        steps,
        steps_at(&h)
    );
    assert_eq!(board_at(&h), board, "the devboard moved");
}

#[test]
fn selected_at_the_end_and_at_the_top_the_wheel_moves_neither() {
    let mut h = long_session();
    click_steps(&mut h);
    let (steps, board) = (steps_at(&h), board_at(&h));
    wheel(&mut h, -300.0);
    assert_eq!((steps_at(&h), board_at(&h)), (steps, board), "at the end");
    wheel(&mut h, 5000.0);
    let (steps, board) = (steps_at(&h), board_at(&h));
    wheel(&mut h, 300.0);
    assert_eq!((steps_at(&h), board_at(&h)), (steps, board), "at the top");
}

#[test]
fn not_selected_the_wheel_moves_the_devboard_and_not_the_steps() {
    let mut h = long_session();
    let (steps, board) = (steps_at(&h), board_at(&h));
    wheel(&mut h, 60.0);
    assert_eq!(h.state().selected, None);
    assert!(
        ((steps_at(&h) - steps) - (board_at(&h) - board)).abs() < f32::EPSILON,
        "the steps moved inside their area"
    );
    assert_ne!(board_at(&h), board, "the devboard stayed");
}

#[test]
fn a_click_outside_and_esc_deselect() {
    let mut h = long_session();
    click_steps(&mut h);
    h.hover_at(egui::pos2(5.0, 5.0));
    h.event(egui::Event::PointerButton {
        pos: egui::pos2(5.0, 5.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: egui::pos2(5.0, 5.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(&mut h);
    assert_eq!(h.state().selected, None, "a click outside");
    click_steps(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().selected, None, "Esc");
}

fn agy_target(pid: u32, live: &std::path::Path) -> Target {
    Target {
        pid: pid.to_string(),
        sid: String::new(),
        label: "build".into(),
        agy: true,
        live: live.to_path_buf(),
    }
}

#[test]
fn an_antigravity_sessions_live_lines_show_as_rows() {
    let live = temp("agy-rows").join("answer.txt.live");
    fs::write(&live, "17:14 start  build session\n17:16 run    git status --porcelain\n17:16 read   pr-watch/BUILDING.md\n").unwrap();
    let mut h = showing(View::open(
        &temp("agy-rows-claude"),
        "SESSIONS",
        agy_target(std::process::id(), &live),
        Arc::default(),
    ));
    until(&mut h, |h| {
        h.query_by_label("pr-watch/BUILDING.md").is_some()
    });
    assert!(
        h.query_by_label("build session").is_some(),
        "the start line"
    );
    assert!(
        h.query_by_label("git status --porcelain").is_some(),
        "the run line"
    );
    assert!(
        h.query_by_label("pr-watch/BUILDING.md").is_some(),
        "the read line"
    );
    assert!(
        h.query_by_label("Session · build · running").is_some(),
        "the process lives"
    );
    assert!(
        h.query_by_label_contains("fold step").is_none(),
        "a line has no whole command or result to open"
    );
}

#[test]
fn an_antigravity_sessions_new_lines_appear_while_it_runs_and_it_ends_with_its_process() {
    let live = temp("agy-follow").join("answer.txt.live");
    fs::write(&live, "17:14 start  build session\n").unwrap();
    let mut h = showing(View::open(
        &temp("agy-follow-claude"),
        "SESSIONS",
        agy_target(std::process::id(), &live),
        Arc::default(),
    ));
    until(&mut h, |h| h.query_by_label("build session").is_some());
    assert!(h.query_by_label("cargo build").is_none());
    let mut file = fs::OpenOptions::new().append(true).open(&live).unwrap();
    std::io::Write::write_all(&mut file, b"17:20 run    cargo build\n").unwrap();
    until(&mut h, |h| h.query_by_label("cargo build").is_some());
    assert!(
        h.query_by_label("cargo build").is_some(),
        "the new line shows while it runs"
    );
}

#[test]
fn an_antigravity_session_whose_process_is_gone_is_read_once_and_ended() {
    let live = temp("agy-ended").join("answer.txt.live");
    fs::write(&live, "17:14 start  build session\n").unwrap();
    let mut h = showing(View::open(
        &temp("agy-ended-claude"),
        "SESSIONS",
        agy_target(2147483000, &live),
        Arc::default(),
    ));
    until(&mut h, |h| {
        h.query_by_label("Session · build · ended").is_some()
    });
    assert!(h.query_by_label("build session").is_some());
}

#[test]
fn steps_parses_both_claude_and_agy_entries_through_session_log() {
    let entries = [
        json!({
            "type": "assistant",
            "timestamp": "2026-11-05T10:00:00Z",
            "message": {
                "content": [
                    {"type": "thinking", "thinking": "pondering"},
                    {"type": "text", "text": "checking now"},
                    {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "echo hi", "description": "say hi"}}
                ]
            }
        }),
        json!({
            "type": "user",
            "timestamp": "2026-11-05T10:00:01Z",
            "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "hi", "is_error": false}]}
        }),
        json!({
            "type": "PLANNER_RESPONSE",
            "step_index": 1,
            "created_at": "2026-11-05T10:00:02Z",
            "content": "running command",
            "tool_calls": [
                {"name": "run_command", "args": {"CommandLine": "cargo check"}},
                {"name": "edit_file", "args": {"Path": "src/lib.rs", "Target": "old", "Replacement": "new"}}
            ]
        }),
    ];
    let h = showing(View::from_entries("SESSIONS", "build", &entries));
    assert!(h.query_by_label("pondering").is_some());
    assert!(h.query_by_label("checking now").is_some());
    assert!(h.query_by_label("say hi").is_some());
    assert!(h.query_by_label("running command").is_some());
    assert!(h.query_by_label("cargo check").is_some());
    assert!(h.query_by_label("src/lib.rs").is_some());
}

#[test]
fn target_of_ended_carries_agy_live_path() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sessionview-agy-ended-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let live = dir.join("ended-build.txt.live");
    fs::write(
        &live,
        "10:00 read   src/lib.rs\n10:01 reply  agy-ended-live-step\n",
    )
    .unwrap();

    let target = Target::of_ended("", "build", true, live.clone());
    assert!(target.agy);
    assert_eq!(target.live, live);

    let view = View::open(
        &dir.join("missing-claude"),
        "SESSIONS",
        target,
        Arc::new(std::sync::Mutex::new(None)),
    );
    let mut h = showing(view);
    until(&mut h, |h| h.query_by_label("src/lib.rs").is_some());
    assert!(h.query_by_label("agy-ended-live-step").is_some());
    assert!(h.query_by_label("Session · build · ended").is_some());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn open_session_toggles_closed_on_repeat_and_switches_on_another_row() {
    let mut board = Board::new(saved());
    let first = || Target::of_ended("sid-1", "first", false, PathBuf::new());
    let second = || Target::of_ended("sid-2", "second", false, PathBuf::new());

    board.open_session("SESSIONS", first());
    assert_eq!(
        board.session.as_ref().map(|v| v.label.as_str()),
        Some("first")
    );

    board.open_session("SESSIONS", first());
    assert!(board.session.is_none());

    board.open_session("SESSIONS", first());
    assert_eq!(
        board.session.as_ref().map(|v| v.label.as_str()),
        Some("first")
    );

    board.open_session("SESSIONS", second());
    assert_eq!(
        board.session.as_ref().map(|v| v.label.as_str()),
        Some("second")
    );

    board.folded.insert("SESSION".into());
    board.open_session("SESSIONS", second());
    assert_eq!(
        board.session.as_ref().map(|v| v.label.as_str()),
        Some("second")
    );
    assert!(!board.folded.contains("SESSION"));
}
