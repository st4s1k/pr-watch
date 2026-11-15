use super::*;
use serde_json::json;

fn made(id: &str, command: &str) -> String {
    json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": id, "name": "Bash", "input": {"command": command}}]}})
    .to_string()
}

fn came(id: &str, text: &str, error: bool) -> String {
    json!({"type": "user", "message": {"content": [
            {"type": "tool_result", "tool_use_id": id, "is_error": error, "content": text}]}})
    .to_string()
}

#[test]
fn the_last_calls_come_with_their_results_and_a_refusal_is_told_from_an_error() {
    let text = [
        made("a", "ls"),
        came("a", "files", false),
        made("b", "cat x"),
        came("b", "No such file", true),
        made("c", "rm -r /"),
        came("c", "PR Watch's guard: that command is not allowed.", true),
        made("d", "pwd"),
    ]
    .join("\n");
    let last = Call::calls_in(&text, 3);
    assert_eq!(last.len(), 3);
    assert_eq!((last[0].error, last[0].refused), (true, false));
    assert_eq!((last[1].error, last[1].refused), (true, true));
    assert_eq!(last[2].result, "", "no result yet");
    assert!(last[1].what.starts_with("Bash "), "{}", last[1].what);
}

#[test]
fn a_cut_first_line_is_skipped() {
    let text = format!(
        "{{\"type\": \"assis\n{}\n{}",
        made("a", "ls"),
        came("a", "x", false)
    );
    assert_eq!(Call::calls_in(&text, 20).len(), 1);
}
