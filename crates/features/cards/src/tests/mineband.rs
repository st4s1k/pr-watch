use serde_json::{json, Value};

use super::MineBand;
use crate::minestate::Kind;

fn answer() -> Value {
    let behind = |number: u32| {
        json!({"repo": "api", "number": number, "title": "PR", "queued": null, "background": null,
            "behindMain": {"branch": "main", "main": "a2f10b0"}, "can": {"solve": false, "rebase": true},
            "wait": {"ticket": "API-12"},
            "thread": {"tell": {"state": "stopped", "name": "API-12-api", "session": "s12"}, "told": {}}, "review": {"findings": []}})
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
    assert_eq!(card["tell"]["moves"][0]["do"], "again");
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
    let now = prw_types::clock::parse("2026-11-23T10:02:00Z").unwrap();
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
    pr["thread"] = json!({"owners": {}, "tell": {"state": "none"}});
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

#[test]
fn a_stopped_pr_counts_under_stopped_and_carries_stays_and_left() {
    let pr = json!({
        "repo": "orders", "number": 14, "title": "Retry on bank timeout",
        "state": "stopped", "current": true,
        "stopped": {"left": "conflicts_with_main", "leftWord": "Conflicts with main"},
        "queued": null, "background": null, "behindMain": null,
        "thread": {"tell": {"state": "none"}, "told": {}},
        "review": {"findings": [{"id": "f1", "severity": "major", "state": "open"}]}
    });
    let mut world = json!({"myPrs": [pr], "background": {"active": true}});
    crate::minestate::on_cards(&mut world, 0);
    let band = MineBand::band(&world, 0);
    assert_eq!(
        band["counts"],
        json!([{"count": 1, "word": "stopped", "strong": false}])
    );
    assert_eq!(
        band["cards"][0]["stopped"],
        json!({
            "left": "Conflicts with main",
            "stays": "Its rebase stays where it stopped, with the files solved so far."
        })
    );
}

#[test]
fn a_stopped_pr_shows_where_it_left_even_with_ready_and_wait_mark() {
    let pr = json!({
        "repo": "orders", "number": 14, "title": "Retry on bank timeout",
        "state": "stopped", "current": true,
        "stopped": {"left": "conflicts_with_main", "leftWord": "Conflicts with main"},
        "queued": null, "background": null, "behindMain": null,
        "thread": {"tell": {"state": "none"}, "told": {}},
        "review": {"findings": [{"id": "f1", "severity": "major", "state": "open"}]},
        "wait": {"mark": {"who": "Lena", "what": "Waiting note"}},
        "ready": {
            "ready": false,
            "missing": [{"point": 1, "kind": "findings", "say": "1 finding", "owner": "you", "n": 1}],
            "line": {
                "state": "not",
                "left": 1,
                "checks": false,
                "items": [{"point": 1, "kind": "findings", "say": "1 finding", "owner": "you", "n": 1}]
            }
        }
    });
    let mut world = json!({"myPrs": [pr], "background": {"active": true}});
    crate::minestate::on_cards(&mut world, 0);
    let band = MineBand::band(&world, 0);
    assert_eq!(
        band["cards"][0]["fact"]["text"],
        "left at Conflicts with main · 1 finding open"
    );
    assert!(band["cards"][0]["fact"]["ready"].is_null());
}

#[test]
fn last_read_reaches_mine_card_and_grows_with_now() {
    let now = prw_types::clock::parse("2026-11-23T12:00:00Z").unwrap();
    let at = now - 12 * 60;
    let mut one = answer();
    one["myPrs"][0]["lastRead"] = json!(prw_types::clock::stamp(at));
    let card = &MineBand::window(&one, now)["cards"][0];
    assert_eq!(card["lastRead"]["age"], "12 min");
    assert_eq!(card["lastRead"]["when"], prw_types::clock::when(at, now));
    assert!(MineBand::window(&one, now)["cards"][1]["lastRead"].is_null());

    let later = &MineBand::window(&one, at + 3600)["cards"][0];
    assert_eq!(later["lastRead"]["age"], "1 h");
}

fn pills(cards: Vec<Value>) -> Value {
    let rows: Vec<Value> = cards
        .into_iter()
        .enumerate()
        .map(|(at, state)| json!({"repo": "orders", "number": at + 1, "mineState": state}))
        .collect();
    MineBand::band(&json!({"myPrs": rows}), 0)
}

fn shaped(kind: Kind, needs: bool) -> Value {
    json!({"kind": kind.name(), "needs": needs})
}

#[test]
fn every_card_lands_in_a_pill_whatever_its_kind_and_whether_it_needs_you() {
    for kind in Kind::ALL {
        for needs in [false, true] {
            let band = pills(vec![shaped(kind, needs)]);
            let sum: u64 = band["counts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pill| pill["count"].as_u64().unwrap())
                .sum();
            assert_eq!(
                sum,
                band["count"].as_u64().unwrap(),
                "{} needs {needs}",
                kind.name()
            );
        }
    }
}

#[test]
fn a_calm_findings_card_is_a_pill_of_its_own() {
    let band = pills(vec![shaped(Kind::Findings, false)]);
    assert_eq!(
        band["counts"],
        json!([{"count": 1, "word": "findings", "strong": false}])
    );
}

#[test]
fn the_pills_keep_their_order() {
    let band = pills(vec![
        shaped(Kind::Clean, false),
        shaped(Kind::Stopped, true),
        shaped(Kind::Findings, true),
    ]);
    let words: Vec<&str> = band["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pill| pill["word"].as_str().unwrap())
        .collect();
    assert_eq!(words, ["needs you", "stopped", "clean"]);
}

#[test]
fn needs_you_uses_singular_at_one_and_plural_at_two() {
    let one = pills(vec![shaped(Kind::Findings, true)]);
    assert_eq!(
        one["counts"],
        json!([{"count": 1, "word": "needs you", "strong": true}])
    );
    let two = pills(vec![
        shaped(Kind::Findings, true),
        shaped(Kind::Findings, true),
    ]);
    assert_eq!(
        two["counts"],
        json!([{"count": 2, "word": "need you", "strong": true}])
    );
}

#[test]
fn the_keys_are_the_keys_of_the_window_cards() {
    let mut window_keys: Vec<String> = MineBand::window(&answer(), 0)["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|card| card["key"].as_str().unwrap().to_string())
        .collect();
    window_keys.sort();
    let mut keys = MineBand::keys(&answer());
    keys.sort();
    assert_eq!(keys, ["api#1", "api#2"]);
    assert_eq!(keys, window_keys);
}

#[test]
fn no_prs_of_mine_have_no_keys() {
    assert_eq!(MineBand::keys(&json!({})), Vec::<String>::new());
}

fn ordered_three() -> Value {
    let pr = |number: u32, active: &str, hover: &str, tell: Value, step: &str| {
        json!({"repo": "api", "number": number, "title": "PR", "activeAt": active,
        "ticketClaim": {"hover": hover}, "thread": {"tell": tell, "told": {}},
        "review": {"findings": []},
        "past": {"reviewed": {
            "head": "9c5502d", "startedAt": "2026-11-23T10:00:00Z", "endedAt": "2026-11-23T10:06:00Z",
            "title": "Reviewed",
            "steps": [{"name": step, "what": "reads the changed files", "state": "done", "why": null, "actions": 1}],
            "did": [[step, "read `src/main.rs`", "to see it", 1, "read"]],
        }}})
    };
    json!({
        "myPrs": [
            pr(1, "2026-11-23T10:00:00Z", "first stored", json!({"state": "none"}), "Code"),
            pr(2, "2026-11-23T12:00:00Z", "second stored", json!({"state": "stopped"}), "Tests"),
            pr(3, "2026-11-23T11:00:00Z", "third stored", json!({"state": "started", "session": "api-3"}), "Ticket"),
        ],
        "background": {"active": true},
    })
}

#[test]
fn each_window_card_carries_the_extras_of_its_own_pr_when_the_sort_moves_them() {
    let world = ordered_three();
    let now = prw_types::clock::parse("2026-11-23T13:00:00Z").unwrap();
    let band = MineBand::window(&world, now);
    let keys: Vec<&str> = band["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|card| card["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["api#2", "api#3", "api#1"]);
    let extras_of = |key: &str| {
        let pr = world["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pr| crate::minerow::Row::of(pr).key() == key)
            .unwrap();
        crate::minerow::Row::of(pr).window_extras(&world, now)
    };
    for field in ["go", "tell", "did"] {
        let all: Vec<Value> = keys
            .iter()
            .map(|key| extras_of(key)[field].clone())
            .collect();
        assert!(
            all[0] != all[1] && all[1] != all[2] && all[0] != all[2],
            "{field} must differ between the PRs: {all:?}"
        );
    }
    for (card, key) in band["cards"].as_array().unwrap().iter().zip(&keys) {
        let extras = extras_of(key);
        for field in ["go", "tell", "did"] {
            assert_eq!(card[field], extras[field], "{field} of {key}");
        }
    }
}

#[test]
fn a_card_says_its_age_without_a_copy_of_when_it_moved() {
    let now = prw_types::clock::parse("2026-11-23T13:00:00Z").unwrap();
    let band = MineBand::window(&ordered_three(), now);
    let card = band["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["key"] == "api#1")
        .unwrap();
    assert!(card.get("activeAt").is_none());
    assert_eq!(card["age"], "3 h");
}
