// The dev chat's Stop hook (src/openquestion.rs): a choice with no quiz is sent back once, and so is a reply that links
// a file with a relative path; the rest passes.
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

// 2026-11-16: the reply "Topic file: [dev/topics/board-latency.md](dev/topics/board-latency.md)" could not be clicked
#[test]
fn a_relative_file_link_is_sent_back_once() {
    let t = turn(&[user(), said("Topic file: [dev/topics/board-latency.md](dev/topics/board-latency.md)")]);
    let reason = OpenQuestion::block(&json!({}), &t, false).expect("sent back");
    assert!(reason.contains("relative-link") && reason.contains("file:///Users/"), "{reason}");
    assert!(OpenQuestion::block(&json!({"stop_hook_active": true}), &t, false).is_none()); // the second stop
    assert!(OpenQuestion::block(&json!({}), &t, true).is_some(), "away: links are still wrong");
}

#[test]
fn links_to_the_web_a_mail_an_anchor_and_file_three_slashes_pass() {
    for link in [
        "[docs](https://example.com/a)",
        "[docs](http://example.com/a)",
        "[me](mailto:a@example.com)",
        "[top](#top)",
        "[topic](file:///Users/x/Workspace/pr-watch/dev/topics/board-latency.md)",
    ] {
        let t = turn(&[user(), said(&format!("See {link}."))]);
        assert!(OpenQuestion::block(&json!({}), &t, false).is_none(), "{link}");
    }
}

#[test]
fn an_absolute_path_without_file_and_a_second_bad_link_are_sent_back() {
    for text in ["[a](/Users/x/a.md)", "[ok](https://x.io) and [b](../b.md)", "[c](file://c.md)"] {
        let t = turn(&[user(), said(text)]);
        assert!(OpenQuestion::block(&json!({}), &t, false).is_some_and(|r| r.contains("relative-link")), "{text}");
    }
}
