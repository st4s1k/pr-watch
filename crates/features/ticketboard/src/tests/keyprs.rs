use serde_json::json;

use super::*;

#[test]
fn only_a_pr_that_names_the_key_in_its_title_or_branch_is_the_tickets() {
    let nodes = json!({"data": {"search": {"nodes": [
        {"number": 41, "url": "https://h/o/r/pull/41", "title": "[ABC-200] Read", "headRefName": "x"},
        {"number": 150, "url": "https://h/o/r/pull/150", "title": "[ABC-99] Column", "headRefName": "feature/ABC-99"},
        {"number": 7, "url": "", "title": "ABC-200", "headRefName": ""}]}}});
    let found: Vec<u64> = key_prs_of(&nodes, "ABC-200")
        .expect("an answer")
        .iter()
        .map(|p| p.number)
        .collect();
    assert_eq!(found, [41]);
    assert!(key_prs_of(&json!({"errors": []}), "ABC-200").is_none());
    assert!(key_prs_of(&json!({"data": null}), "ABC-200").is_none());
}
