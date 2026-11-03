// The dev chat's Stop hook (src/openquestion.rs): a choice with no quiz is sent back once; the rest passes.
use board_window::openquestion::block;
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
    assert!(block(&json!({}), &t, false).is_some());
    assert!(block(&json!({"stop_hook_active": true}), &t, false).is_none()); // the second stop
}

#[test]
fn a_quiz_in_the_turn_remote_mode_and_an_open_question_pass() {
    let quiz = turn(&[user(), asked(), said("Move it to next? Yes?")]);
    assert!(block(&json!({}), &quiz, false).is_none());
    let t = turn(&[user(), said("Move it to next? Yes?")]);
    assert!(block(&json!({}), &t, true).is_none());
    assert!(block(&json!({}), &turn(&[user(), said("What's next?")]), false).is_none());
    assert!(block(&json!({}), &turn(&[user(), said("Done, queued.")]), false).is_none());
}

#[test]
fn a_quiz_of_an_earlier_turn_does_not_count() {
    let t = turn(&[user(), asked(), user(), said("Ship it?")]);
    assert!(block(&json!({}), &t, false).is_some());
}
