use super::Settings;
use crate::github::MergeMethod;
use serde_json::json;
use std::collections::BTreeSet;

fn names(set: BTreeSet<String>) -> Vec<String> {
    set.into_iter().collect()
}

fn config(all: serde_json::Value) -> Settings {
    Settings::from(json!({
        "auto_review": {"on": all},
        "repos": [
            {"repo": "acme/orders"},
            {"repo": "acme/billing", "auto_review": false},
            {"repo": "acme/.github", "name": "github", "auto_review": true},
        ],
    }))
}

#[test]
fn a_repo_turned_off_is_not_auto_reviewed_and_all_off_leaves_none() {
    assert_eq!(
        names(config(json!(true)).auto_reviewed()),
        ["github", "orders"]
    );
    assert!(config(json!(false)).auto_reviewed().is_empty());
}

#[test]
fn a_repo_is_found_by_its_name_or_the_last_part_of_its_address() {
    let settings = config(json!(true));
    assert!(settings.repo_auto_review("orders"));
    assert!(settings.repo_auto_review("github"));
    assert!(!settings.repo_auto_review("billing"));
    assert!(settings.repo_auto_review("unknown"));
}

#[test]
fn automatic_review_is_on_until_the_config_says_off() {
    assert!(Settings::from(json!({})).auto_review());
    assert!(!Settings::from(json!({"auto_review": {"on": false}})).auto_review());
}

#[test]
fn the_merge_method_is_the_one_chosen_and_squash_otherwise() {
    let chosen =
        |method: &str| Settings::from(json!({"auto_merge": {"method": method}})).merge_method();
    assert_eq!(chosen("merge"), MergeMethod::Merge);
    assert_eq!(chosen("rebase"), MergeMethod::Rebase);
    assert_eq!(chosen("octopus"), MergeMethod::Squash);
    assert_eq!(
        Settings::from(json!({})).merge_method(),
        MergeMethod::Squash
    );
}
