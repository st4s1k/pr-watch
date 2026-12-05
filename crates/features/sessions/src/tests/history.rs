use super::*;
use prw_core::cli::Cli;
use serde_json::json;
use std::path::PathBuf;

fn log_in(name: &str, entries: &[serde_json::Value]) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("prw-history-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("claude-1.jsonl");
    let lines: Vec<String> = entries
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    std::fs::write(&path, lines.join("\n")).unwrap();
    (dir, path)
}

#[test]
fn the_history_gives_the_last_prompts_and_answers_and_no_tool_output() {
    let (dir, path) = log_in(
        "last",
        &[
            json!({"type": "user", "message": {"content": "first question"}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "first answer"}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "TOOL-OUTPUT"}]}}),
            json!({"type": "user", "message": {"content": "second question"}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "second answer"}]}}),
        ],
    );
    let history = History {
        name: "s-1".into(),
        log: Some(SessionLog::at(Cli::Claude, path)),
    };
    assert_eq!(
        history.read(Some(2)),
        "prompt: second question\nanswer: second answer\n"
    );
    let all = history.read(None);
    assert_eq!(all.lines().count(), 4, "{all}");
    assert!(!all.contains("TOOL-OUTPUT"), "{all}");
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn a_session_with_no_log_says_no_history_is_kept() {
    let history = History {
        name: "s-2".into(),
        log: None,
    };
    assert_eq!(history.read(None), "No history is kept for s-2.\n");
}
