use serde_json::json;

use super::{Outward, OutwardHit};

#[test]
fn outward_finds_each_tool_and_ai_phrase_case_insensitively() {
    for (text, want) in [
        (
            "Approved this scope on PR Watch before planning.",
            "PR Watch",
        ),
        ("approved on pr watch", "PR Watch"),
        ("approved on PR\nWatch", "PR Watch"),
        ("Check pr-watch logs.", "pr-watch"),
        ("Synced via ticket-workflow.", "ticket-workflow"),
        ("Built with Claude Code.", "Claude Code"),
        ("Reviewed by claude.", "Claude"),
        ("Drafted in Antigravity.", "Antigravity"),
        ("Co-Authored-By: Helper <a@b.test>", "Co-Authored-By"),
    ] {
        assert_eq!(Outward::find(text), Some(want), "{text}");
    }
}

#[test]
fn outward_respects_word_boundaries_and_markers() {
    for clean in [
        "Fixed retry timeout on order checks.",
        "Claudette verified staging.",
        "McClaude reviewed the query.",
        "<!-- pr-watch:push-note -->\nFixed retry timeout.",
        "<sub>\u{1F916} Written by AI. It can be wrong.</sub>",
    ] {
        assert_eq!(Outward::find(clean), None, "{clean}");
    }
    assert_eq!(
        Outward::find("<!-- pr-watch:push-note -->\nApproved on PR Watch."),
        Some("PR Watch")
    );
}

#[test]
fn outward_does_not_double_report_claude_inside_claude_code() {
    let hits = Outward::find_all("Claude Code and Claude.");
    assert_eq!(
        hits,
        vec![
            OutwardHit {
                at: 0,
                phrase: "Claude Code"
            },
            OutwardHit {
                at: 16,
                phrase: "Claude"
            },
        ]
    );
}

#[test]
fn outward_scans_nested_and_split_json_text() {
    let split = json!({
        "type": "doc",
        "content": [{
            "type": "paragraph",
            "content": [
                {"type": "text", "text": "Approved on PR"},
                {"type": "text", "text": " Watch."}
            ]
        }]
    });
    assert_eq!(Outward::find_in_json(&split), Some("PR Watch"));
    assert_eq!(
        Outward::find_in_json(&json!({"summary": "Fix retry timeout"})),
        None
    );
}

#[test]
fn outward_allows_only_repos_named_pr_watch() {
    assert!(Outward::allows_repo("pr-watch"));
    assert!(Outward::allows_repo("pr-watch-dev"));
    assert!(Outward::allows_repo("PR-Watch-Remote"));
    assert!(!Outward::allows_repo("orders"));
    assert!(!Outward::allows_repo("watch-service"));
}
