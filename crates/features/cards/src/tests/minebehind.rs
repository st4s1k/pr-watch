use serde_json::json;

use super::BehindBody;

#[test]
fn a_conflict_on_main_with_no_tip_has_rebase_now() {
    let pr = json!({"repo": "orders", "number": 301, "behindMain": {"branch": "main", "onMain": true, "conflicts": true}});
    let answer = json!({});
    let body = BehindBody::of(&pr, &answer, 0, &|_| None);
    assert_eq!(body.json("conflict")["now"]["state"], "button");
}

#[test]
fn a_conflict_on_another_pr_has_no_rebase_now() {
    let pr = json!({"repo": "orders", "number": 301, "behindMain": {"branch": "x", "pr": 166, "conflicts": true}});
    let answer = json!({});
    let body = BehindBody::of(&pr, &answer, 0, &|_| None);
    assert!(body.json("conflict")["now"].is_null());
}

#[test]
fn a_conflict_on_a_plain_branch_has_no_rebase_now() {
    let pr = json!({"repo": "orders", "number": 301, "behindMain": {"branch": "x", "onMain": false, "conflicts": true}});
    let answer = json!({});
    let body = BehindBody::of(&pr, &answer, 0, &|_| None);
    assert!(body.json("conflict")["now"].is_null());
}
