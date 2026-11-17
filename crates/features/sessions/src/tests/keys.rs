use serde_json::json;

use super::*;

#[test]
fn a_ticket_is_followed_by_its_story_and_the_subtasks_of_both_and_by_no_other_row() {
    let data = json!({
        "rows": [
            {"key": "ORD-5", "parent": null},
            {"key": "ORD-6", "subtask": true, "parent": {"key": "ORD-5"}},
        ],
        "family": [
            {"key": "ORD-7", "subtask": true, "parent": {"key": "ORD-5"}},
            {"key": "ORD-8", "subtask": true, "parent": {"key": "ORD-9"}},
        ],
    });
    assert_eq!(Keys::keys_of("ORD-5", &data), ["ORD-5", "ORD-6", "ORD-7"]);
    assert_eq!(Keys::keys_of("ORD-6", &data), ["ORD-6", "ORD-5", "ORD-7"]);
    assert_eq!(Keys::keys_of("ORD-8", &data), ["ORD-8", "ORD-9"]);
    assert_eq!(
        Keys::keys_of("ORD-8", &json!(null)),
        ["ORD-8"],
        "no read kept"
    );
}

#[test]
fn a_task_under_an_epic_leaves_the_epic_and_its_other_tasks_out() {
    let data = json!({
        "rows": [
            {"key": "ORD-1", "subtask": false, "parent": {"key": "ORD-100"}},
            {"key": "ORD-2", "subtask": false, "parent": {"key": "ORD-100"}},
        ],
    });
    assert_eq!(Keys::keys_of("ORD-1", &data), ["ORD-1"]);
}
