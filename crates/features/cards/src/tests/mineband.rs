use serde_json::{json, Value};

use super::MineBand;

/// The status with two PRs of yours, both behind main, and the background running.
fn answer() -> Value {
    let behind = |number: u32| {
        json!({"repo": "api", "number": number, "title": "PR", "queued": null, "background": null,
            "behindMain": {"branch": "main", "main": "302518f"}, "wait": {"ticket": "API-12"},
            "thread": {"tell": {"state": "ended"}, "told": {}}, "review": {"findings": []}})
    };
    json!({
        "myPrs": [behind(1), behind(2)],
        "background": {"active": true}, "autoReview": {"hours": {"active": true}},
    })
}

#[test]
fn the_window_band_carries_what_the_window_draws_on_each_card() {
    let band = MineBand::window(&answer(), 0);
    let card = &band["cards"][0];
    assert_eq!(card["go"]["do"], "review-mine");
    assert_eq!(card["waitTicket"], "API-12");
    assert_eq!(card["sendAll"], false);
    assert_eq!(card["tell"]["moves"][0]["do"], "start");
    assert!(card.get("open").is_none());
    assert!(card.get("planOpen").is_none());
}

#[test]
fn the_window_band_names_the_prs_rebase_all_behind_takes_when_there_are_two() {
    let band = MineBand::window(&answer(), 0);
    assert_eq!(band["rebaseAll"], json!(["api#1", "api#2"]));
    let mut one = answer();
    one["myPrs"].as_array_mut().unwrap().pop();
    assert_eq!(MineBand::window(&one, 0)["rebaseAll"], json!([]));
}

#[test]
fn the_web_band_stays_as_it_was() {
    let band = MineBand::band(&answer(), 0);
    assert!(band["cards"][0]["go"].is_null());
    assert!(band["rebaseAll"].is_null());
}

#[test]
fn a_card_with_a_finished_pass_carries_what_it_did_as_the_panel() {
    let mut one = answer();
    one["myPrs"][0]["past"] = json!({"reviewed": {
        "head": "9c5502d", "startedAt": "2026-11-23T10:00:00Z", "endedAt": "2026-11-23T10:06:00Z", "title": "Reviewed",
        "steps": [{"name": "Code", "what": "reads the changed files", "state": "done", "why": null, "actions": 2}],
        "did": [["Code", "read `src/upload.rs`", "to see the loop", 2, "read"]],
    }});
    let band = MineBand::window(&one, 0);
    let panel = &band["cards"][0]["did"];
    assert_eq!(panel["title"], "What the review did");
    assert_eq!(panel["steps"][0]["name"], "Code");
    assert_eq!(
        panel["steps"][0]["rows"][0]["what"][1],
        json!({"t": "src/upload.rs", "code": true})
    );
    assert!(band["cards"][1]["did"].is_null());
}
