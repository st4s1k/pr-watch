// The dev guard's picture rule (src/pngread.rs): a quiz that names a .png is held once unless the session read that
// picture first. The fixture is the 2026-11-07 02:11 case: a quiz on settings-two-columns.png, the picture never read.
use prw_dev::held::{hold, World};
use serde_json::{json, Value};

const PNG: &str = "dev/mockups/settings-two-columns/settings-two-columns.png";

fn read(path: &str) -> Value {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Read", "input": {"file_path": path}}]}})
}

fn bash(cmd: &str) -> Value {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": cmd}}]}})
}

// What the dev chat did before the 02:11 quiz: read the topic and the page's html, listed the folder, never the picture
fn before_the_quiz() -> Vec<Value> {
    vec![
        read("/Users/x/Workspace/pr-watch/dev/topics/settings-two-columns.md"),
        read("/Users/x/Workspace/pr-watch/dev/mockups/settings-two-columns/settings-two-columns.html"),
        bash("ls dev/mockups/settings-two-columns"),
    ]
}

// The picture rule alone: pngopen.rs has its own tests, and these fixtures name a relative path and never open it
fn unread(held: Option<String>) -> bool {
    held.is_some_and(|h| h.contains("png-unread"))
}

// A world with a transcript of these lines; the hook for a quiz that names PNG in its question and an option
fn quiz_after(name: &str, lines: Vec<Value>) -> (Value, World, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("dev-guard-png-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let transcript = dir.join("session.jsonl");
    std::fs::write(&transcript, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let hook = json!({
        "tool_name": "AskUserQuestion",
        "transcript_path": transcript,
        "tool_input": {"questions": [{
            "question": format!("Which settings layout, {PNG}?"),
            "options": [{"label": "Two columns", "description": ""}, {"label": "One column", "description": ""}],
        }]},
    });
    let world = World { decisions: dir.join("none.md"), held_dir: dir.join("held"), sessions: String::new() };
    (hook, world, dir)
}

#[test]
fn a_quiz_on_a_picture_the_session_never_read_is_held_once() {
    let (hook, world, dir) = quiz_after("unread", before_the_quiz());
    let held = hold(&hook, &world).expect("held");
    assert!(held.contains("held once") && held.contains(PNG), "{held}");
    assert!(held.contains(&format!("open {PNG}")), "{held}");
    assert!(hold(&hook, &world).is_none(), "the second send passes");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_quiz_passes_when_the_picture_was_read_first() {
    let mut lines = before_the_quiz();
    lines.push(read("/Users/x/Workspace/pr-watch/dev/mockups/settings-two-columns/settings-two-columns.png"));
    let (hook, world, dir) = quiz_after("read", lines);
    assert!(!unread(hold(&hook, &world)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_resized_copy_counts_only_when_the_session_made_it_from_that_picture() {
    let copy = "/tmp/settings-two-columns-small.png";
    let made = bash(&format!("sips -Z 1200 {PNG} --out {copy}"));
    let other = bash(&format!("sips -Z 1200 dev/mockups/other/other.png --out {copy}"));
    let mut ok = before_the_quiz();
    ok.extend([made, read(copy)]);
    let (hook, world, dir) = quiz_after("copy", ok);
    assert!(!unread(hold(&hook, &world)), "a copy made from the picture counts");
    let mut stray = before_the_quiz();
    stray.extend([other, read(copy)]);
    let (hook, world, dir2) = quiz_after("stray", stray);
    assert!(unread(hold(&hook, &world)), "a same-named copy made from another picture does not");
    let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(dir2));
}

#[test]
fn a_quiz_that_names_no_picture_passes() {
    let (mut hook, world, dir) = quiz_after("none", before_the_quiz());
    hook["tool_input"]["questions"][0]["question"] = json!("Which colour for the button?");
    assert!(hold(&hook, &world).is_none());
    let _ = std::fs::remove_dir_all(dir);
}
