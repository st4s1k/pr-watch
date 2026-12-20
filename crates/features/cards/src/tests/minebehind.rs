use serde_json::json;

use super::BehindBody;

#[test]
fn a_conflict_on_main_with_no_tip_has_no_rebase_now() {
    let pr = json!({"repo": "orders", "number": 301, "behindMain": {"branch": "main", "onMain": true, "conflicts": true}, "can": {"solve": true, "rebase": false}});
    let answer = json!({});
    let body = BehindBody::of(&pr, &answer, 0);
    assert!(body.json("conflict")["now"].is_null());
}

#[test]
fn a_conflict_on_another_pr_has_no_rebase_now() {
    let pr = json!({"repo": "orders", "number": 301, "behindMain": {"branch": "x", "pr": 166, "conflicts": true}});
    let answer = json!({});
    let body = BehindBody::of(&pr, &answer, 0);
    assert!(body.json("conflict")["now"].is_null());
}

#[test]
fn a_conflict_on_a_plain_branch_has_no_rebase_now() {
    let pr = json!({"repo": "orders", "number": 301, "behindMain": {"branch": "x", "onMain": false, "conflicts": true}});
    let answer = json!({});
    let body = BehindBody::of(&pr, &answer, 0);
    assert!(body.json("conflict")["now"].is_null());
}

#[test]
fn rebase_all_takes_the_cards_behind_main_that_no_rebase_runs_on() {
    let behind = |repo: &str, number: u32| json!({"repo": repo, "number": number, "behindMain": {"branch": "main", "main": "a2f10b0"}, "can": {"rebase": true}});
    let fork = json!({"repo": "orders", "number": 9, "fork": true, "behindMain": {"branch": "main", "main": "a2f10b0"}, "can": {"rebase": false}});
    let level = json!({"repo": "orders", "number": 8});
    let (one, two, running) = (behind("api", 1), behind("api", 2), behind("web", 3));
    let answer = json!({"autoRebase": {"running": ["web#3"]}});
    let all = [&one, &two, &running, &fork, &level];
    assert_eq!(BehindBody::all_behind(&all, &answer), ["api#1", "api#2"]);
}

#[test]
fn auto_rebase_line_stays_in_fixing_without_live_session_and_hides_on_a_fork() {
    let answer = json!({"autoRebase": {"on": true}});
    let fixing = json!({
        "repo": "orders", "number": 301, "state": "fixing", "live": [],
        "behindMain": {"branch": "main", "main": "a2f10b0"},
        "can": {"solve": false, "rebase": false}, "fork": false,
    });
    let body = BehindBody::of(&fixing, &answer, 0).json("behind");
    assert_eq!(body["note"]["kind"], "auto");
    assert!(body["now"].is_null());

    let mut fork = fixing;
    fork["fork"] = json!(true);
    let body = BehindBody::of(&fork, &answer, 0).json("behind");
    assert!(body["note"].is_null());
}
