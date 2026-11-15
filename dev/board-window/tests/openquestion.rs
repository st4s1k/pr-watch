// The dev chat's Stop hook (src/openquestion.rs): a choice with no quiz is sent back once; the rest passes.
use prw_dev::openquestion::OpenQuestion;
use serde_json::json;

fn said(text: &str) -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}}).to_string()
}
fn asked() -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "AskUserQuestion", "input": {}}]}}).to_string()
}
fn user() -> String {
    json!({"type": "user", "message": {"content": "go"}}).to_string()
}
fn turn(lines: &[String]) -> String {
    lines.join("\n")
}

#[test]
fn a_choice_with_no_quiz_is_sent_back_once() {
    let t = turn(&[user(), said("Done.\nMove it to next? Yes?")]);
    assert!(OpenQuestion::block(&json!({}), &t, false).is_some());
    assert!(OpenQuestion::block(&json!({"stop_hook_active": true}), &t, false).is_none()); // the second stop
}

#[test]
fn a_quiz_in_the_turn_away_mode_and_an_open_question_pass() {
    let quiz = turn(&[user(), asked(), said("Move it to next? Yes?")]);
    assert!(OpenQuestion::block(&json!({}), &quiz, false).is_none());
    let t = turn(&[user(), said("Move it to next? Yes?")]);
    assert!(OpenQuestion::block(&json!({}), &t, true).is_none());
    assert!(OpenQuestion::block(&json!({}), &turn(&[user(), said("What's next?")]), false).is_none());
    assert!(OpenQuestion::block(&json!({}), &turn(&[user(), said("Done, queued.")]), false).is_none());
}

#[test]
fn a_quiz_of_an_earlier_turn_does_not_count() {
    let t = turn(&[user(), asked(), user(), said("Ship it?")]);
    assert!(OpenQuestion::block(&json!({}), &t, false).is_some());
}

/// The hook's binary run in a HOME whose dev-mode.json says `mode`: its exit code on a reply that ends with a choice
fn stop_in(mode: &str) -> Option<i32> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("openq-{mode}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".pr-watch")).unwrap();
    std::fs::write(home.join(".pr-watch/dev-mode.json"), json!({"mode": mode}).to_string()).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_dev-open-question")).env("HOME", &home).stdin(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let hook = json!({"session_title": "pr-watch-dev", "last_assistant_message": "Move it to next? Yes?"});
    child.stdin.take().unwrap().write_all(hook.to_string().as_bytes()).unwrap();
    let code = child.wait().unwrap().code();
    let _ = std::fs::remove_dir_all(&home);
    code
}

#[test]
fn a_choice_in_mode_away_passes_and_the_same_choice_in_normal_goes_back() {
    assert_eq!(stop_in("away"), Some(0));
    assert_eq!(stop_in("normal"), Some(2));
}

#[test]
fn the_old_modes_night_remote_and_backpack_pass_a_choice_too() {
    for old in ["night", "remote", "backpack"] {
        assert_eq!(stop_in(old), Some(0), "{old}");
    }
}
