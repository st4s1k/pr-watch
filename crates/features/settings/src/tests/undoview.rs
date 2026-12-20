use super::*;

#[test]
fn each_line_names_the_setting_and_words_its_values_in_settings_units() {
    let preview = json!({"changes": [
            {"key": "check_interval", "now": 900, "back": 300},
            {"key": "check_interval2", "now": true, "back": false},
            {"key": "repos", "now": ["web"], "back": ["api"]},
            {"key": "tickets.jira_moves.start.status", "now": "Done", "back": "—"},
        ], "at": "2026-11-05T14:32:00Z", "by": "Settings", "mark": "abc"});
    let list = UndoView::view(&preview);
    let rows = list["rows"].as_array().unwrap();
    let line = |key: &str| rows.iter().find(|r| r["key"] == key).unwrap().clone();
    assert_eq!(line("check_interval")["section"], "General");
    assert_eq!(line("check_interval")["label"], "Check PRs every");
    assert_eq!(line("check_interval")["what"], "15 min → 5 min");
    assert_eq!(line("check_interval2")["what"], "on → off");
    assert_eq!(line("repos")["what"], "+ api, − web");
    assert_eq!(
        line("tickets.jira_moves.start.status")["label"],
        "Jira moves · Start · status"
    );
    assert_eq!(list["at"], "2026-11-05 14:32:00");
    assert_eq!(rows[0]["section"], "General", "Settings' order of sections");
}

#[test]
fn a_change_of_the_references_is_named_after_its_setting() {
    let preview = json!({"changes": [{"key": "reference_repos", "now": ["~/a"], "back": []}]});
    let row = UndoView::view(&preview)["rows"][0].clone();
    assert_eq!(row["section"], "Repos & rules");
    assert_eq!(row["label"], "Reference repos");
}

#[test]
fn a_change_to_the_second_host_copy_of_a_repo_is_listed() {
    let old = json!({"repos": [
        {"repo": "acme/orders", "name": "orders"},
        {"repo": "acme/orders", "name": "orders-2", "host": "git.acme.example"},
    ]});
    let new = json!({"repos": [
        {"repo": "acme/orders", "name": "orders"},
        {"repo": "acme/orders", "name": "orders-2", "host": "git.acme.example", "auto_review": false},
    ]});
    let said = crate::changes::Changes::between(&old, &new).said();
    assert_eq!(said, "repos.orders-2.auto_review: null → false");
}
