use serde_json::{json, Value};

use super::MineBand;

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

#[test]
fn detail_names_one_owner_when_fixing_and_when_your_call() {
    let mut pr = json!({
        "repo": "api", "number": 191, "title": "Fix it", "state": "fixing",
        "url": "https://github.com/acme/api/pull/191", "branch": "feat",
        "autoFix": {"on": true}, "fixPush": {"on": true},
        "current": true,
        "review": {
            "reviewedAt": "2026-11-23T09:00:00Z",
            "findings": [
                {"id": "f1", "title": "One", "severity": "major", "state": "open", "mark": ""},
                {"id": "f2", "title": "Two", "severity": "minor", "state": "done", "mark": "done"}
            ]
        },
        "fromReviewers": {"threads": []},
        "calls": [{"id": "f1", "text": "f1: no agreement"}],
        "live": [{"fix": true, "who": "API-10-api-191-fix", "busy": true, "now": "Editing", "nowSince": "2026-11-23T10:00:00Z", "text": "Editing"}],
        "thread": {
            "owners": {"f1": {"kind": "on it", "who": "API-10-api-191-fix", "since": "2026-11-23T10:00:00Z"}},
            "tell": {"state": "started", "session": "API-10-api-191-fix", "name": "API-10-api-191-fix", "told": {"at": "2026-11-23T09:59:00Z"}}
        },
        "ready": {
            "ready": false,
            "missing": [
                {"point": 1, "kind": "findings", "say": "1 finding · API-10-api-191-fix", "owner": "API-10-api-191-fix", "n": 1}
            ],
            "line": {
                "state": "not", "left": 1, "checks": false,
                "items": [
                    {"point": 1, "kind": "findings", "say": "1 finding · API-10-api-191-fix", "owner": "API-10-api-191-fix", "n": 1}
                ]
            }
        }
    });
    let now = prw_core::clock::parse("2026-11-23T10:02:00Z").unwrap();
    let mut world = json!({"myPrs": [pr.clone()], "background": {"active": true}});
    crate::minestate::on_cards(&mut world, now);
    let band = MineBand::window(&world, now);
    let card = &band["cards"][0];
    assert_eq!(
        card["calls"], 0,
        "live fix owns it, no needs your call: {card}"
    );
    assert_ne!(
        card["steps"][1]["state"], "you",
        "Fix cell must not say your call: {}",
        card["steps"][1]
    );
    assert!(
        card["fold"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["owner"]["kind"] != "you" && row["owner"]["kind"] != "call"),
        "Fixing must not name you/call as owner: {}",
        card["fold"]
    );

    pr["state"] = json!("your_call");
    pr["live"] = json!([]);
    pr["thread"] = json!({"owners": {}, "tell": {"state": "ended"}});
    pr["ready"]["missing"] =
        json!([{"point": 7, "kind": "calls", "say": "Waits for your call · you", "owner": "you"}]);
    pr["ready"]["line"]["items"] =
        json!([{"point": 7, "kind": "calls", "say": "Waits for your call · you", "owner": "you"}]);
    let mut world = json!({"myPrs": [pr], "background": {"active": true}});
    crate::minestate::on_cards(&mut world, now);
    let band = MineBand::window(&world, now);
    let card = &band["cards"][0];
    assert_eq!(card["calls"], 1, "{card}");
    assert_eq!(card["steps"][1]["state"], "you", "{}", card["steps"][1]);
    assert_eq!(card["steps"][1]["fact"], "1 of 2 · your call");
    assert_eq!(card["fold"]["rows"][0]["owner"]["kind"], "call");
}
