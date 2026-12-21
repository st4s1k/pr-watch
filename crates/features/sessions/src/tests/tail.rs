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
    let last = Call::from_entries(SessionLog::parse(Cli::Claude, &text), 3, 0);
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
    assert_eq!(
        Call::from_entries(SessionLog::parse(Cli::Claude, &text), 20, 0).len(),
        1
    );
}

#[test]
fn a_call_before_the_start_is_not_counted_and_each_line_has_its_time() {
    let stamped = |entry: String, at: &str| {
        let mut value: serde_json::Value = serde_json::from_str(&entry).unwrap();
        value["timestamp"] = json!(at);
        value.to_string()
    };
    let (before, after) = ("2026-11-02T08:00:00Z", "2026-11-02T10:00:00Z");
    let text = [
        stamped(made("a", "ls"), before),
        came("a", "files", false),
        stamped(made("b", "pwd"), after),
        came("b", "/work", false),
    ]
    .join("\n");
    let since = clock::parse("2026-11-02T09:00:00Z").unwrap();
    let kept = Call::from_entries(SessionLog::parse(Cli::Claude, &text), 20, since);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].what.contains("pwd"), "{}", kept[0].what);
    assert_eq!(kept[0].at, clock::parse(after).unwrap());
    assert!(
        kept[0].line().starts_with(&clock::local_time(kept[0].at)),
        "{}",
        kept[0].line()
    );
}
