use serde_json::{json, Value};

use super::Merge;

#[test]
fn a_key_the_form_did_not_change_keeps_the_value_the_file_has_now() {
    let before = json!({"jira_team": "old", "me": "me"});
    let form = json!({"jira_team": "old", "me": "ann"});
    let fresh = json!({"jira_team": "platform", "me": "me"});
    let merged = Merge::of(&before, &form).onto(&fresh);
    assert_eq!(merged, json!({"jira_team": "platform", "me": "ann"}));
}

#[test]
fn a_key_the_form_changed_takes_the_form_value() {
    let before = json!({"jira_team": "old"});
    let form = json!({"jira_team": "new"});
    let fresh = json!({"jira_team": "other", "me": "me"});
    let merged = Merge::of(&before, &form).onto(&fresh);
    assert_eq!(merged, json!({"jira_team": "new", "me": "me"}));
}

#[test]
fn a_key_the_form_removed_is_removed_and_one_it_never_had_stays() {
    let before = json!({"gone": 1, "kept": 1});
    let form = json!({"kept": 1});
    let fresh = json!({"gone": 1, "kept": 1, "later": 2});
    let merged = Merge::of(&before, &form).onto(&fresh);
    assert_eq!(merged, json!({"kept": 1, "later": 2}));
}

#[test]
fn a_default_the_form_filled_in_does_not_undo_a_value_saved_meanwhile() {
    let before = json!({"me": "me"});
    let form = json!({"me": "me", "usage": {"window": null, "week": null}, "jira_team": ""});
    let fresh = json!({"me": "me", "usage": {"window": 5}, "jira_team": "platform"});
    let merged = Merge::of(&before, &form).onto(&fresh);
    assert_eq!(merged["usage"]["window"], json!(5));
    assert_eq!(merged["usage"]["week"], json!(null));
    assert_eq!(merged["jira_team"], json!("platform"));
}

#[test]
fn a_nested_key_changed_beside_another_nested_key_keeps_both() {
    let before = json!({"usage": {"week": 1, "window": 2}});
    let form = json!({"usage": {"week": 9, "window": 2}});
    let fresh = json!({"usage": {"week": 1, "window": 7}});
    let merged = Merge::of(&before, &form).onto(&fresh);
    assert_eq!(merged["usage"], json!({"week": 9, "window": 7}));
}

#[test]
fn repo_rows_merge_by_repo_a_changed_row_a_new_row_and_a_dropped_row() {
    let before =
        json!({"repos": [{"repo": "acme/api"}, {"repo": "acme/web"}, {"repo": "acme/old"}]});
    let form = json!({"repos": [
        {"repo": "acme/api", "name": "api"}, {"repo": "acme/web"}, {"repo": "acme/new"}]});
    let fresh = json!({"repos": [
        {"repo": "acme/api"}, {"repo": "acme/web", "auto_review": false}, {"repo": "acme/old"}]});
    let merged = Merge::of(&before, &form).onto(&fresh);
    assert_eq!(
        merged["repos"],
        json!([
            {"repo": "acme/api", "name": "api"},
            {"repo": "acme/web", "auto_review": false},
            {"repo": "acme/new"},
        ])
    );
}

fn merged_references(before: &Value, form: &Value, fresh: &Value) -> Value {
    let of = |list: &Value| json!({"reference_repos": list});
    Merge::of(&of(before), &of(form)).onto(&of(fresh))["reference_repos"].clone()
}

#[test]
fn reference_repos_keep_the_changes_of_the_form_and_of_the_file() {
    let merged = merged_references(
        &json!(["a", "b"]),
        &json!(["a", "b", "c"]),
        &json!(["b", "d"]),
    );
    assert_eq!(merged, json!(["b", "d", "c"]));
}

#[test]
fn a_reference_repo_added_by_the_form_and_the_file_is_there_once() {
    let merged = merged_references(
        &json!(["a"]),
        &json!(["a", "c", "e"]),
        &json!(["a", "d", "c"]),
    );
    assert_eq!(merged, json!(["a", "d", "c", "e"]));
}

#[test]
fn a_first_reference_repo_joins_the_first_one_saved_meanwhile() {
    let form = json!({"reference_repos": ["a"]});
    let fresh = json!({"reference_repos": ["b"]});
    let merged = Merge::of(&json!({}), &form).onto(&fresh);
    assert_eq!(merged["reference_repos"], json!(["b", "a"]));
}

#[test]
fn reference_repos_take_the_form_order_when_the_file_did_not_change() {
    let merged = merged_references(&json!(["a", "b"]), &json!(["b", "a"]), &json!(["a", "b"]));
    assert_eq!(merged, json!(["b", "a"]));
}
