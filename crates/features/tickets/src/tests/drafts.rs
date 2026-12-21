use prw_types::statedir::StateDir;
use serde_json::json;

use super::Drafts;
use prw_types::fresh_dir;

#[test]
fn named_reads_a_windows_draft_path_in_chat_text() {
    let dir = fresh_dir("prw-drafts");
    let drafts = Drafts {
        state_dir: &StateDir::new(dir.clone()),
        key: "PRJ-1",
    };
    let (cut, found) =
        drafts.named(r"Saved C:\Users\dev\.pr-watch\tickets\PRJ-7\jira-comment-1.md for you.");
    assert_eq!(cut, "Saved jira-comment-1.md for you.");
    assert_eq!(
        found,
        vec![json!({"key": "PRJ-7", "name": "jira-comment-1.md"})]
    );
    let _ = std::fs::remove_dir_all(&dir);
}
