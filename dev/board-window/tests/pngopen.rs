// The dev guard's open rule (src/pngopen.rs): a quiz about a picture is held once unless `open <png>` ran in the
// same turn and every png path in the turn's words is absolute. The fixture is the 2026-11-08 02:13 case: a quiz
// naming dev/topics/images/sources-place-mock.png, the picture read but never opened.
use prw_dev::held::{hold, World};
use serde_json::{json, Value};

const REL: &str = "dev/topics/images/sources-place-mock.png";
const ABS: &str = "/Users/x/Workspace/pr-watch/dev/topics/images/sources-place-mock.png";

fn user(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": text}})
}

fn result() -> Value {
    json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t", "content": "ok"}]}})
}

fn said(text: &str) -> Value {
    json!({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}})
}

fn call(name: &str, input: Value) -> Value {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": name, "input": input}]}})
}

fn bash(cmd: &str) -> Value {
    call("Bash", json!({"command": cmd}))
}

// A quiz whose question names `named`, after these transcript lines
fn quiz_after(name: &str, named: &str, lines: Vec<Value>) -> (Value, World, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("dev-guard-open-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let transcript = dir.join("session.jsonl");
    std::fs::write(&transcript, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let hook = json!({
        "tool_name": "AskUserQuestion",
        "transcript_path": transcript,
        "tool_input": {"questions": [{
            "question": format!("Where should Sources sit, {named}?"),
            "options": [{"label": "Left", "description": ""}, {"label": "Right", "description": ""}],
        }]},
    });
    let world = World { decisions: dir.join("none.md"), held_dir: dir.join("held"), sessions: String::new() };
    (hook, world, dir)
}

// The turn before the 02:13 quiz: the maintainer asked, the chat read the picture, never opened it
fn read_not_opened(png: &str) -> Vec<Value> {
    vec![user("where does Sources go?"), call("Read", json!({"file_path": png})), result()]
}

#[test]
fn a_quiz_on_a_picture_never_opened_is_held_once_and_says_so() {
    let (hook, world, dir) = quiz_after("closed", REL, read_not_opened(ABS));
    let held = hold(&hook, &world).expect("held");
    assert!(held.contains("held once") && held.contains("png-not-opened") && held.contains(&format!("open {REL}")), "{held}");
    assert!(held.contains("png-not-absolute") && held.contains(REL), "{held}");
    assert!(hold(&hook, &world).is_none(), "the second send passes");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_quiz_passes_when_open_ran_this_turn_and_the_path_is_absolute() {
    let mut lines = read_not_opened(ABS);
    lines.extend([bash(&format!("open {ABS}")), result(), said(&format!("Picture: {ABS}"))]);
    let (hook, world, dir) = quiz_after("ok", ABS, lines);
    assert!(hold(&hook, &world).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_open_from_before_the_maintainers_last_message_does_not_count() {
    let mut lines = vec![user("show it"), bash(&format!("open {ABS}")), result()];
    lines.extend(read_not_opened(ABS));
    let (hook, world, dir) = quiz_after("old", ABS, lines);
    let held = hold(&hook, &world).expect("held");
    assert!(held.contains("png-not-opened") && !held.contains("png-not-absolute"), "{held}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_relative_path_in_the_assistants_words_holds_even_when_the_question_is_clean() {
    let mut lines = read_not_opened(ABS);
    lines.extend([bash(&format!("open {ABS}")), result(), said(&format!("I drew it: {REL}"))]);
    let (hook, world, dir) = quiz_after("said", ABS, lines);
    let held = hold(&hook, &world).expect("held");
    assert!(held.contains("png-not-absolute") && !held.contains("png-not-opened"), "{held}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_quiz_that_names_no_picture_passes_and_other_tools_are_never_held() {
    let (mut hook, world, dir) = quiz_after("none", ABS, vec![user("hi")]);
    hook["tool_input"]["questions"][0]["question"] = json!("Which colour?");
    assert!(hold(&hook, &world).is_none());
    let bash_call = json!({"tool_name": "Bash", "tool_input": {"command": format!("ls {REL}")}, "transcript_path": hook["transcript_path"]});
    assert!(hold(&bash_call, &world).is_none());
    let _ = std::fs::remove_dir_all(dir);
}
