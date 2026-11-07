// A session's steps under its card (sessionview.rs): a long command is one row, a cut result opens whole on a click, an
// error is red, an ended session opens by its session id, a session with no transcript says so, a line cut mid-write is
// read once. The view is shown under the Sessions card, which is drawn open or folded alike.
mod common;
use common::{drawn_from, saved, settle, texts_and_dots, H, WIDE};
use prw_dev::sessionview::{follow, Target, View};
use prw_dev::theme::RED;
use prw_dev::Board;
use egui_kittest::kittest::Queryable;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn call(id: &str, name: &str, input: Value) -> Value {
    json!({"type": "assistant", "timestamp": "2026-11-05T10:00:00Z", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}})
}

fn answer(id: &str, text: &str, error: bool) -> Value {
    json!({"type": "user", "timestamp": "2026-11-05T10:00:01Z", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": text, "is_error": error}]}})
}

fn words(text: &str) -> Value {
    json!({"type": "assistant", "timestamp": "2026-11-05T10:00:00Z", "message": {"content": [{"type": "text", "text": text}]}})
}

/// The board with this view under its Sessions card
fn showing(view: View) -> H {
    let mut board = Board::new(saved());
    board.session = Some(view);
    drawn_from(board, WIDE)
}

/// Draws until `done` holds (5 s at most): a thread's answer comes between frames
fn until(h: &mut H, done: impl Fn(&H) -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !done(h) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
        settle(h);
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_long_command_row_is_one_line() {
    let command = format!("cd /w && {}", "x".repeat(1000));
    let h = showing(View::from_entries("SESSIONS", "build", &[call("t1", "Bash", json!({"command": command}))]));
    let head = h.get_by_label_contains("xxxxxxxxxx");
    assert!(head.rect().height() <= 22.0, "{:?}", head.rect());
    assert!(h.query_by_label_contains("cd /w").is_none(), "the folder is dropped from the headline");
}

#[test]
fn a_cut_result_opens_whole_on_a_click() {
    let text: Vec<String> = (1..=400).map(|i| format!("out {i}")).collect();
    let steps = [call("t1", "Bash", json!({"command": "make", "description": "Build it"})), answer("t1", &text.join("\n"), false)];
    let mut h = showing(View::from_entries("SESSIONS", "build", &steps));
    assert!(h.query_by_label("out 3").is_some());
    assert!(h.query_by_label("out 4").is_none(), "three lines show");
    // by accesskit, not the pointer: the board scrolls this step up under its sticky header (y 9.5), which takes a click there
    h.get_by_label("fold step 1").click_accesskit();
    settle(&mut h);
    assert!(h.query_by_label("out 400").is_some(), "the whole result shows");
}

#[test]
fn an_error_row_is_red() {
    let steps = [call("t1", "Bash", json!({"command": "false"})), answer("t1", "boom happened", true)];
    let h = showing(View::from_entries("SESSIONS", "build", &steps));
    let (texts, _) = texts_and_dots(&h);
    let line = texts.iter().find(|t| t.words == "boom happened").expect("the result line is drawn");
    assert_eq!(line.colour, RED);
}

#[test]
fn an_ended_session_opens_by_its_sid() {
    let claude = temp("ended");
    fs::create_dir_all(claude.join("projects/x")).unwrap();
    fs::write(claude.join("projects/x/sid-1.jsonl"), format!("{}\n", words("hello from claude"))).unwrap();
    let target = Target { pid: String::new(), sid: "sid-1".into(), label: "build".into(), agy: false };
    let mut h = showing(View::open(&claude, "SESSIONS", target, Arc::default()));
    until(&mut h, |h| h.query_by_label("Session · build · ended").is_some());
    assert!(h.query_by_label("hello from claude").is_some());
    assert!(h.query_by_label("Session · build · ended").is_some());
}

#[test]
fn a_session_with_no_transcript_says_so() {
    let claude = temp("none");
    let target = Target { pid: "2147483000".into(), sid: String::new(), label: "build".into(), agy: false };
    let mut h = showing(View::open(&claude, "SESSIONS", target, Arc::default()));
    until(&mut h, |h| h.query_by_label_contains("No transcript").is_some());
    assert!(h.query_by_label_contains("No transcript for this session").is_some());
}

#[test]
fn a_line_cut_mid_write_is_read_once() {
    let path = temp("follow").join("log.jsonl");
    let (first, second) = (words("first words").to_string(), words("second words").to_string());
    let cut = second.len() / 2;
    fs::write(&path, format!("{first}\n{}", &second[..cut])).unwrap();
    let (mut waits, mut got) = (0, Vec::<String>::new());
    let ended = follow(
        &path,
        || false,
        &mut |e: Value| {
            got.push(e["message"]["content"][0]["text"].as_str().unwrap().to_string());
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
        false // the card was closed
    };
    assert!(!follow(&path, || true, &mut once, &mut || true, 3.0));
    assert_eq!(seen, 1, "it stops at the first entry");
    assert!(!follow(&path, || true, &mut |_| true, &mut || false, 3.0), "a wait that fails ends it too");
}
