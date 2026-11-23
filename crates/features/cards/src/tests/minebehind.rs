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

#[test]
fn rebase_all_takes_the_cards_behind_main_that_no_rebase_runs_on() {
    let behind = |repo: &str, number: u32| json!({"repo": repo, "number": number, "behindMain": {"branch": "main", "main": "302518f"}});
    let fork = json!({"repo": "orders", "number": 9, "fork": true, "behindMain": {"branch": "main", "main": "302518f"}});
    let level = json!({"repo": "orders", "number": 8});
    let (one, two, running) = (behind("api", 1), behind("api", 2), behind("web", 3));
    let answer = json!({"autoRebase": {"running": ["web#3"]}});
    let all = [&one, &two, &running, &fork, &level];
    assert_eq!(BehindBody::all_behind(&all, &answer), ["api#1", "api#2"]);
}
