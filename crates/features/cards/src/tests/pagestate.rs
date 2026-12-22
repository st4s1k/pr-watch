use prw_answers::merged::{MergedFacts, MergedSource};
use serde_json::json;

use super::PageState;

#[test]
fn the_whole_object_names_the_keys_of_a_merged_row_and_not_the_branch_there() {
    let state = PageState {
        rest: json!({"title": "PR Watch"}),
        merged: MergedSource {
            mine: vec![MergedFacts::default()],
            prs: Vec::new(),
        },
        timeline: Vec::new(),
    };
    let whole = state.json();
    let mut keys: Vec<&str> = whole["merged"]["mine"][0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "author",
            "authorName",
            "authorYou",
            "branch",
            "branchState",
            "branchTip",
            "byYou",
            "deploys",
            "fork",
            "hand",
            "mergedAt",
            "mergedBy",
            "moreCommits",
            "newCommits",
            "number",
            "refused",
            "repo",
            "title",
            "url",
            "usedBy"
        ]
    );
    assert_eq!(whole["merged"]["prs"], json!([]));
    assert_eq!(whole["title"], "PR Watch");
}
