use serde_json::json;

use super::PrState;

#[test]
fn each_word_of_github_is_one_state() {
    let parse = |state: &str| PrState::parse(&json!({"state": state}));
    assert_eq!(parse("OPEN"), PrState::Open);
    assert_eq!(parse("CLOSED"), PrState::Closed);
    assert_eq!(parse("DRAFT"), PrState::Unknown);
    assert_eq!(PrState::parse(&json!({})), PrState::Unknown);
}

#[test]
fn a_merge_carries_its_commit_when_github_names_one() {
    let merged = json!({"state": "MERGED", "mergeCommit": {"oid": "1a2b3c4d5e6f"}});
    assert_eq!(
        PrState::parse(&merged),
        PrState::Merged {
            sha: "1a2b3c4d5e6f".into()
        }
    );
    let bare = PrState::parse(&json!({"state": "MERGED"}));
    assert_eq!(bare, PrState::Merged { sha: String::new() });
}
