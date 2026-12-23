use prw_answers::did::DidPart;
use prw_answers::myprs::{Band, Count, StoppedInfo};
use serde_json::{json, Value};

use super::MineBand;
use crate::minestate::Kind;
use crate::pageheader::PageHeader;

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
    let band = MineBand::window(&PageHeader::calm(), &answer(), 0);
    let card = &band.cards[0];
    assert_eq!(card.go.as_ref().unwrap().word, "review-mine");
    assert_eq!(card.wait_ticket, "API-12");
    assert!(!card.send_all);
    assert_eq!(card.tell.as_ref().unwrap().moves[0].word, "again");
}

#[test]
fn the_window_band_names_the_prs_rebase_all_behind_takes_when_there_are_two() {
    let band = MineBand::window(&PageHeader::calm(), &answer(), 0);
    assert_eq!(band.rebase_all, ["api#1", "api#2"]);
    let mut one = answer();
    one["myPrs"].as_array_mut().unwrap().pop();
    assert_eq!(
        MineBand::window(&PageHeader::calm(), &one, 0).rebase_all,
        Vec::<String>::new()
    );
}

#[test]
fn the_web_band_stays_as_it_was() {
    let band = MineBand::band(&PageHeader::calm(), &answer(), 0);
    assert!(band.cards[0].go.is_none());
    assert_eq!(band.rebase_all, Vec::<String>::new());
}

#[test]
fn a_card_with_a_finished_pass_carries_what_it_did_as_the_panel() {
    let mut one = answer();
    one["myPrs"][0]["past"] = json!({"reviewed": {
        "head": "9c5502d", "startedAt": "2026-11-23T10:00:00Z", "endedAt": "2026-11-23T10:06:00Z", "title": "Reviewed",
        "steps": [{"name": "Code", "what": "reads the changed files", "state": "done", "why": null, "actions": 2}],
        "did": [["Code", "read `src/upload.rs`", "to see the loop", 2, "read"]],
    }});
    let band = MineBand::window(&PageHeader::calm(), &one, 0);
    let panel = band.cards[0].did.as_ref().unwrap();
    assert_eq!(panel.title, "What the review did");
    assert_eq!(panel.steps[0].name, "Code");
    assert_eq!(
        panel.steps[0].rows[0].what[1],
        DidPart {
            t: "src/upload.rs".into(),
            code: true,
        }
    );
    assert!(band.cards[1].did.is_none());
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
    crate::minestate::on_cards(&PageHeader::calm(), &mut world, now);
    let band = MineBand::window(&PageHeader::calm(), &world, now);
    let card = &band.cards[0];
    assert_eq!(
        card.calls, 0,
        "live fix owns it, no needs your call: {card:?}"
    );
    assert_ne!(
        card.steps[1].state, "you",
        "Fix cell must not say your call: {:?}",
        card.steps[1]
    );
    assert!(
        card.fold
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .all(|row| row.owner.kind != "you" && row.owner.kind != "call"),
        "Fixing must not name you/call as owner: {:?}",
        card.fold
    );

    pr["state"] = json!("your_call");
    pr["live"] = json!([]);
    pr["thread"] = json!({"owners": {}, "tell": {"state": "none"}});
    pr["ready"]["missing"] =
        json!([{"point": 7, "kind": "calls", "say": "Waits for your call · you", "owner": "you"}]);
    pr["ready"]["line"]["items"] =
        json!([{"point": 7, "kind": "calls", "say": "Waits for your call · you", "owner": "you"}]);
    let mut world = json!({"myPrs": [pr], "background": {"active": true}});
    crate::minestate::on_cards(&PageHeader::calm(), &mut world, now);
    let band = MineBand::window(&PageHeader::calm(), &world, now);
    let card = &band.cards[0];
    assert_eq!(card.calls, 1, "{card:?}");
    assert_eq!(card.steps[1].state, "you", "{:?}", card.steps[1]);
    assert_eq!(card.steps[1].fact, "1 of 2 · your call");
    assert_eq!(card.fold.as_ref().unwrap().rows[0].owner.kind, "call");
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
    crate::minestate::on_cards(&PageHeader::calm(), &mut world, 0);
    let band = MineBand::band(&PageHeader::calm(), &world, 0);
    assert_eq!(
        band.counts,
        vec![Count {
            count: 1,
            word: "stopped".into(),
            strong: false,
        }]
    );
    assert_eq!(
        band.cards[0].stopped,
        Some(StoppedInfo {
            left: "Conflicts with main".into(),
            stays: "Its rebase stays where it stopped, with the files solved so far.".into(),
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
    crate::minestate::on_cards(&PageHeader::calm(), &mut world, 0);
    let band = MineBand::band(&PageHeader::calm(), &world, 0);
    let fact = band.cards[0].fact.as_ref().unwrap();
    assert_eq!(fact.text, "left at Conflicts with main · 1 finding open");
    assert_eq!(fact.ready, None);
}

#[test]
fn last_read_reaches_mine_card_and_grows_with_now() {
    let now = prw_types::clock::parse("2026-11-23T12:00:00Z").unwrap();
    let at = now - 12 * 60;
    let mut one = answer();
    one["myPrs"][0]["lastRead"] = json!(prw_types::clock::stamp(at));
    let band = MineBand::window(&PageHeader::calm(), &one, now);
    let last_read = band.cards[0].last_read.as_ref().unwrap();
    assert_eq!(last_read.age, "12 min");
    assert_eq!(last_read.when, prw_types::clock::when(at, now));
    assert_eq!(band.cards[1].last_read, None);

    let later = MineBand::window(&PageHeader::calm(), &one, at + 3600);
    assert_eq!(later.cards[0].last_read.as_ref().unwrap().age, "1 h");
}

fn pills(cards: Vec<Value>) -> Band {
    let rows: Vec<Value> = cards
        .into_iter()
        .enumerate()
        .map(|(at, state)| json!({"repo": "orders", "number": at + 1, "mineState": state}))
        .collect();
    MineBand::band(&PageHeader::calm(), &json!({"myPrs": rows}), 0)
}

fn shaped(kind: Kind, needs: bool) -> Value {
    json!({"kind": kind.name(), "needs": needs})
}

#[test]
fn every_card_lands_in_a_pill_whatever_its_kind_and_whether_it_needs_you() {
    for kind in Kind::ALL {
        for needs in [false, true] {
            let band = pills(vec![shaped(kind, needs)]);
            let sum: usize = band.counts.iter().map(|pill| pill.count).sum();
            assert_eq!(sum, band.count, "{} needs {needs}", kind.name());
        }
    }
}

#[test]
fn a_calm_findings_card_is_a_pill_of_its_own() {
    let band = pills(vec![shaped(Kind::Findings, false)]);
    assert_eq!(
        band.counts,
        vec![Count {
            count: 1,
            word: "findings".into(),
            strong: false,
        }]
    );
}

#[test]
fn the_pills_keep_their_order() {
    let band = pills(vec![
        shaped(Kind::Clean, false),
        shaped(Kind::Stopped, true),
        shaped(Kind::Findings, true),
    ]);
    let words: Vec<&str> = band.counts.iter().map(|pill| pill.word.as_str()).collect();
    assert_eq!(words, ["needs you", "stopped", "clean"]);
}

#[test]
fn needs_you_uses_singular_at_one_and_plural_at_two() {
    let one = pills(vec![shaped(Kind::Findings, true)]);
    assert_eq!(
        one.counts,
        vec![Count {
            count: 1,
            word: "needs you".into(),
            strong: true,
        }]
    );
    let two = pills(vec![
        shaped(Kind::Findings, true),
        shaped(Kind::Findings, true),
    ]);
    assert_eq!(
        two.counts,
        vec![Count {
            count: 2,
            word: "need you".into(),
            strong: true,
        }]
    );
}

#[test]
fn the_keys_are_the_keys_of_the_window_cards() {
    let mut window_keys: Vec<String> = MineBand::window(&PageHeader::calm(), &answer(), 0)
        .cards
        .into_iter()
        .map(|card| card.key)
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
    let header = PageHeader::calm();
    let band = MineBand::window(&header, &world, now);
    let keys: Vec<&str> = band.cards.iter().map(|card| card.key.as_str()).collect();
    assert_eq!(keys, ["api#2", "api#3", "api#1"]);
    let card_of = |key: &str| {
        let pr = world["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pr| crate::minerow::Row::of(pr).key() == key)
            .unwrap();
        crate::minerow::Row::of(pr).card(&header, now, true)
    };
    let singles: Vec<_> = keys.iter().map(|key| card_of(key)).collect();
    assert!(singles[0].go != singles[1].go && singles[1].go != singles[2].go);
    assert!(singles[0].tell != singles[1].tell && singles[1].tell != singles[2].tell);
    assert!(singles[0].did != singles[1].did && singles[1].did != singles[2].did);
    for (card, single) in band.cards.iter().zip(&singles) {
        assert_eq!(card.go, single.go, "go of {}", card.key);
        assert_eq!(card.tell, single.tell, "tell of {}", card.key);
        assert_eq!(card.did, single.did, "did of {}", card.key);
    }
}

#[test]
fn a_card_says_its_age_without_a_copy_of_when_it_moved() {
    let now = prw_types::clock::parse("2026-11-23T13:00:00Z").unwrap();
    let band = MineBand::window(&PageHeader::calm(), &ordered_three(), now);
    let card = band.cards.iter().find(|card| card.key == "api#1").unwrap();
    assert_eq!(card.age.as_deref(), Some("3 h"));
}
