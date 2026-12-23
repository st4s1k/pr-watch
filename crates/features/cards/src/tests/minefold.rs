use crate::minefold::MineFold;
use crate::pageheader::PageHeader;
use prw_types::clock;
use serde_json::{json, Value};

const NOW: &str = "2026-11-02T10:00:00Z";

fn fold(pr: &Value) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    serde_json::to_value(MineFold::of(
        pr,
        &PageHeader::default(),
        clock::parse(NOW).unwrap(),
    ))
    .unwrap()
}

fn card(findings: Value, items: Value, more: Value) -> Value {
    let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
        "review": {"reviewedAt": "2026-11-02T09:22:00Z"},
        "ready": {"line": {"state": "not", "left": 1}}});
    pr["review"]["findings"] = findings;
    pr["ready"]["line"]["items"] = items.clone();
    pr["ready"]["missing"] = items;
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            pr[key] = value;
        }
    }
    pr
}

fn point(number: u32, kind: &str, say: &str, owner: &str) -> Value {
    json!({"point": number, "kind": kind, "say": say, "owner": owner})
}

fn ids(fold: &Value) -> Vec<&str> {
    let rows = fold["rows"].as_array().unwrap();
    rows.iter().map(|row| row["id"].as_str().unwrap()).collect()
}

fn finding(id: &str, severity: &str, more: Value) -> Value {
    let mut found = json!({"id": id, "severity": severity, "problem": format!("Problem {id}. More words."),
        "file": "src/limits.rs", "line": 25});
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            found[key] = value;
        }
    }
    found
}

fn told_session() -> Value {
    json!({"state": "telling", "name": "API-12-orders", "session": "s1", "number": 12,
        "told": {"status": "told", "at": "2026-11-02T09:55:00Z"}})
}

#[test]
fn rows_follow_the_points_and_a_criterion_a_finding_names_is_that_findings_row() {
    let findings = json!([
        finding("f1", "major", json!({})),
        finding("f2", "critical", json!({"ac": "5"})),
    ]);
    let items = json!([
        point(1, "findings", "2 findings · you", "you"),
        point(6, "running", "test running", "GitHub"),
    ]);
    let drawn = fold(&card(findings.clone(), items, json!({})));
    assert_eq!(
        ids(&drawn),
        ["f2", "f1", "running-test running"],
        "critical first"
    );
    let running = &drawn["rows"][2];
    assert_eq!(running["mark"], "run");
    assert_eq!(running["owner"]["name"], "GitHub");

    let by_gap = json!([
        point(3, "gap", "AC 5 is not met · you", "you"),
        point(
            5,
            "questions",
            "A question waits · a teammate",
            "a teammate"
        ),
    ]);
    let mut gap = by_gap[0].clone();
    gap["ac"] = json!("5");
    let drawn = fold(&card(findings, json!([gap, by_gap[1]]), json!({})));
    assert_eq!(
        ids(&drawn),
        ["f2", "questions-A question waits · a teammate"],
        "the finding that names the criterion is its row, and no other finding is listed"
    );
}

#[test]
fn a_finding_told_to_a_session_names_it_and_a_finding_nobody_has_is_yours() {
    let findings = json!([finding("f1", "major", json!({"title": "A short title"}))]);
    let items = json!([point(1, "findings", "1 finding · API-12", "API-12")]);
    let told = fold(&card(
        findings.clone(),
        items.clone(),
        json!({"thread": {"tell": told_session()}}),
    ));
    let owner = &told["rows"][0]["owner"];
    assert_eq!(
        (&owner["kind"], &owner["name"]),
        (&json!("told"), &json!("API-12"))
    );
    assert_eq!(told["rows"][0]["title"], "A short title");

    let alone = fold(&card(findings.clone(), items.clone(), json!({})));
    let owner = &alone["rows"][0]["owner"];
    assert_eq!(
        (&owner["kind"], &owner["name"]),
        (&json!("you"), &json!("You"))
    );

    let owners =
        json!({"f1": {"kind": "on it", "who": "API-7-orders", "since": "2026-11-02T09:57:00Z"}});
    let elsewhere = fold(&card(
        findings,
        items,
        json!({"thread": {"owners": owners}}),
    ));
    let owner = &elsewhere["rows"][0]["owner"];
    assert_eq!(
        (&owner["kind"], &owner["name"]),
        (&json!("session"), &json!("API-7"))
    );
}

#[test]
fn a_call_with_comments_open_has_its_own_row_beside_the_comments_row() {
    let threads = json!([{"id": "PRRT_1", "label": "c1", "by": "lena", "path": "src/a.rs", "line": 8,
        "said": {"state": "your call"}, "comments": [{"by": "lena", "text": "Why not reuse it?"}]}]);
    let call = point(
        7,
        "calls",
        "Remote: protected branch update refused · you",
        "you",
    );
    let items = json!([point(2, "comments", "1 comment · you", "you"), call]);
    let more = json!({"state": "your_call", "fromReviewers": {"threads": threads},
        "thread": {"tell": {"state": "none"}}});
    let drawn = fold(&card(json!([]), items, more));
    assert_eq!(ids(&drawn), ["comments-1 comment · you", "ended"]);
    let row = &drawn["rows"][1];
    assert_eq!(row["title"], "Remote: protected branch update refused");
    assert_eq!(
        (&row["kind"], &row["call"]),
        (&json!("ended"), &json!(true))
    );
    assert!(row.get("open").is_none());
    assert_eq!(row["owner"]["kind"], "call");
    assert_eq!(
        row["owner"]["start"], true,
        "nobody has it: Start a fix session"
    );
}

#[test]
fn a_new_call_is_a_new_part_so_what_you_kept_for_an_old_one_is_forgotten() {
    let call = point(7, "calls", "Fix sessions ended · you", "you");
    let part = |thread: &str| {
        let threads =
            json!([{"id": thread, "label": "c1", "by": "lena", "comments": [{"text": "Why?"}]}]);
        let more = json!({"state": "your_call", "fromReviewers": {"threads": threads},
            "thread": {"tell": {"state": "none"}}});
        let drawn = fold(&card(json!([]), json!([call.clone()]), more));
        drawn["rows"][0]["part"].clone()
    };
    assert_eq!(part("PRRT_1"), json!("row ended PRRT_1"));
    assert_ne!(
        part("PRRT_1"),
        part("PRRT_2"),
        "the next call starts as it starts"
    );
}

#[test]
fn the_group_over_open_items_with_nobody_never_says_starts_at() {
    let findings = json!([finding("f1", "major", json!({}))]);
    let items = json!([point(1, "findings", "1 finding · you", "you")]);
    let tell = json!({"state": "none", "startsAt": "2026-11-02T10:07:00Z"});
    let drawn = fold(&card(findings, items, json!({"thread": {"tell": tell}})));
    let owner = drawn["rows"][0]["owner"].to_string();
    assert!(owner.contains("No session"), "{owner}");
    assert!(!owner.to_lowercase().contains("starts at"), "{owner}");
}

#[test]
fn a_rows_clock_is_in_its_owners_hover_only_when_it_differs_from_its_groups() {
    let findings = json!([
        finding("f1", "major", json!({})),
        finding("f2", "major", json!({})),
        finding("f3", "major", json!({})),
    ]);
    let owners = json!({
        "f1": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"},
        "f2": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:51:00Z"},
        "f3": {"kind": "sent", "who": "API-12-orders", "at": "2026-11-02T09:55:00Z"},
    });
    let items = json!([point(1, "findings", "3 findings · API-12", "API-12")]);
    let more = json!({"thread": {"tell": told_session(), "owners": owners}});
    let drawn = fold(&card(findings, items, more));
    let hover = |at: usize| drawn["rows"][at]["owner"]["title"].clone();
    assert_eq!(hover(0), "on it 3 min · told 09:55", "the group's own");
    assert_eq!(hover(1), "on it 3 min · told 09:55 · on it 9 min");
    assert_eq!(hover(2), "on it 3 min · told 09:55 · told 09:55");
}

#[test]
fn the_green_line_names_the_clear_points_and_optional_checks_fold_apart() {
    let findings = json!([finding("f1", "major", json!({}))]);
    let items = json!([point(3, "gap", "AC 2 is not met · you", "you")]);
    let mut gap = items[0].clone();
    gap["ac"] = json!("2");
    let ci =
        json!({"state": "amber", "passed": 9, "failing": [{"name": "lint", "required": false}]});
    let drawn = fold(&card(findings.clone(), json!([gap]), json!({"ci": ci})));
    let green = drawn["green"].as_str().unwrap();
    assert_eq!(green, "Comments, waits, questions, your call: clear");
    assert!(
        !green.contains("checks"),
        "optional checks fold apart: {green}"
    );
    assert_eq!(
        drawn["soft"]["summary"],
        "1 optional check failed · 9 passed"
    );
    assert_eq!(drawn["soft"]["rows"][0]["owner"]["kind"], "soft");
    assert_eq!(drawn["soft"]["rows"][0]["mark"], "check-soft");

    let items = json!([
        point(1, "review", "Review", "you"),
        point(2, "comments", "1 comment · you", "you")
    ]);
    let none = fold(&card(json!([]), items, json!({})));
    assert_eq!(
        none["green"],
        "Criteria, waits, questions, checks, your call: clear"
    );
    assert_eq!(none["soft"], json!(null));
    let heads = fold(&card(
        json!([]),
        json!([]),
        json!({"ready": {"missing": [], "headsUp": ["the doc lags"],
        "line": {"state": "not", "left": 1, "items": [point(1, "wait", "It waits · you", "you")]}}}),
    ));
    assert_eq!(heads["heads"], json!(["the doc lags"]));
}

#[test]
fn a_ready_pr_has_no_rows() {
    let ready =
        json!({"missing": [], "line": {"state": "ready", "left": 0, "checks": false, "items": []}});
    let drawn = fold(&card(json!([]), json!([]), json!({"ready": ready})));
    assert_eq!(drawn["line"]["state"], "ready");
    assert_eq!(drawn["rows"], json!([]));
    assert_eq!(drawn["green"], "");
    let unchecked = json!({"repo": "orders", "number": 12});
    assert_eq!(fold(&unchecked), json!(null), "no ready check, no fold");
}

#[test]
fn a_no_group_you_owner_says_capital_you() {
    let items = json!([point(7, "push", "Fixes not pushed", "you")]);
    let drawn = fold(&card(json!([]), items, json!({})));
    let owner = &drawn["rows"][0]["owner"];
    assert_eq!(owner["kind"], "you", "{owner}");
    assert_eq!(owner["name"], "You", "{owner}");
    assert_eq!(owner["said"], "You", "{owner}");
}

#[test]
fn claimed_pr_names_session_and_hides_acts() {
    let claim = json!({
        "key": "API-12",
        "name": "ORD-734-orders",
        "line": "Claimed by ORD-734-orders · idle since 01:22",
        "closed": "claimed by ORD-734-orders",
        "hover": "Claimed by ORD-734-orders. Claim hands it to PR Watch."
    });
    let findings = json!([finding("f1", "major", json!({}))]);
    let items = json!([
        point(1, "findings", "1 finding · you", "you"),
        point(6, "failing", "test failed · you", "you"),
        point(6, "conflict", "Conflicts with main · you", "you"),
        point(9, "change", "1 change handed · you", "you"),
    ]);
    let mut pr = card(
        findings,
        items,
        json!({
            "ci": {"state": "red", "failing": [{"name": "test", "required": true, "run": true, "canRerun": true}]},
            "behindMain": {"main": "3 commits", "behind": 3, "conflicts": true, "onMain": true},
            "can": {"solve": true, "rebase": false},
            "handed": [{"id": "h1", "open": true, "what": "Rename it", "by": "ORD-734-orders", "at": "2026-11-02T09:30:00Z"}],
            "thread": {"tell": told_session()},
            "ticketClaim": claim,
        }),
    );
    let now = clock::parse(NOW).unwrap();
    let answer = PageHeader::calm();

    let drawn = fold(&pr);
    for row in drawn["rows"].as_array().unwrap() {
        assert_eq!(
            row["owner"],
            json!({"kind": "plain", "name": "ORD-734-orders", "said": "ORD-734-orders"})
        );
    }

    let opened = serde_json::to_value(MineFold::of(&pr, &answer, now)).unwrap();
    let rows = opened["rows"].as_array().unwrap();
    let by_kind = |kind: &str| {
        rows.iter()
            .find(|r| r["kind"] == kind)
            .unwrap_or_else(|| panic!("missing {kind}"))
    };
    assert_eq!(by_kind("finding")["opens"]["send"], false);
    assert_eq!(by_kind("check")["opens"]["rerun"]["state"], "");
    assert_eq!(by_kind("conflict")["opens"]["now"], Value::Null);
    assert_eq!(by_kind("conflict")["opens"]["solve"], Value::Null);
    assert_eq!(by_kind("change")["opens"]["markDone"], false);

    assert_eq!(
        crate::minebehind::BehindBody::all_behind(&[&pr], &answer),
        Vec::<String>::new()
    );

    let go = crate::minego::MineGo::of(&pr, &answer, now).unwrap();
    assert_eq!(go.words, "Review now");
    assert!(go.off);
    assert_eq!(
        go.tip,
        "Claimed by ORD-734-orders. Claim hands it to PR Watch."
    );

    pr["background"] = json!({"phase": "reviewing"});
    assert_eq!(crate::minego::MineGo::of(&pr, &answer, now), None);

    pr.as_object_mut().unwrap().remove("ticketClaim");
    pr.as_object_mut().unwrap().remove("background");
    let plain_go = crate::minego::MineGo::of(&pr, &answer, now).unwrap();
    assert!(!plain_go.off);
    assert_eq!(
        crate::minebehind::BehindBody::all_behind(&[&pr], &answer),
        Vec::<String>::new()
    );
    pr["can"] = json!({"solve": false, "rebase": true});
    assert_eq!(
        crate::minebehind::BehindBody::all_behind(&[&pr], &answer),
        vec!["orders#12"]
    );
}

#[test]
fn claimed_behind_main_row_omits_rebase_act_from_title() {
    let claim = json!({
        "key": "API-12",
        "name": "ORD-734-orders",
        "line": "Claimed by ORD-734-orders · idle since 01:22",
        "closed": "claimed by ORD-734-orders",
        "hover": "Claimed by ORD-734-orders. Claim hands it to PR Watch."
    });
    let items = json!([{
        "point": 6,
        "kind": "behind",
        "say": "Behind main · you",
        "owner": "you",
        "act": "Rebase now"
    }]);
    let mut pr = card(
        json!([]),
        items,
        json!({
            "behindMain": {"main": "3 commits", "behind": 3, "conflicts": false, "onMain": true},
            "ticketClaim": claim,
        }),
    );

    let drawn = fold(&pr);
    let behind_row = drawn["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["kind"] == "behind")
        .unwrap();
    assert_eq!(behind_row["title"], "Behind main");

    pr.as_object_mut().unwrap().remove("ticketClaim");
    let plain = fold(&pr);
    let plain_row = plain["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["kind"] == "behind")
        .unwrap();
    assert_eq!(plain_row["title"], "Behind main: Rebase now");
}

#[test]
fn the_ready_fold_skips_a_finding_already_there() {
    let findings = json!([
        finding("f1", "major", json!({})),
        finding("f2", "critical", json!({"existing": true})),
    ]);
    let items = json!([point(1, "findings", "1 finding · you", "you")]);
    assert_eq!(ids(&fold(&card(findings, items, json!({})))), ["f1"]);
}

#[test]
fn your_go_wait_row_starts_open_and_other_wait_starts_closed() {
    let items = json!([
        point(4, "go", "Your go", "you"),
        point(4, "wait", "Waits for Lena", "Lena"),
    ]);
    let drawn = fold(&card(json!([]), items, json!({})));
    let rows = drawn["rows"].as_array().unwrap();
    let go = rows.iter().find(|row| row["kind"] == "go").unwrap();
    let wait = rows.iter().find(|row| row["kind"] == "wait").unwrap();
    assert_eq!(go["call"], true);
    assert_eq!(wait["call"], false);
}

#[test]
fn clear_summary_excludes_review_when_only_existing_critical_finding_remains() {
    let findings = json!([finding("f1", "critical", json!({"existing": true}))]);
    let drawn = fold(&card(findings, json!([]), json!({})));
    assert_eq!(
        drawn["green"],
        "Comments, criteria, waits, questions, checks, your call: clear"
    );
}

#[test]
fn a_change_handed_to_a_session_you_stopped_telling_is_with_no_session() {
    let owner = |stopped: bool, state: &str| {
        let mut tell = told_session();
        tell["state"] = json!(state);
        tell["stopped"] = json!(stopped);
        let handed = json!([{"id": "h1", "open": true, "what": "Rename it", "by": "a terminal", "at": "2026-11-02T09:30:00Z"}]);
        let live = json!([{"fix": true, "who": "API-12-orders", "text": "fix"}]);
        let items = json!([point(9, "change", "1 change handed · you", "you")]);
        let more = json!({"handed": handed, "live": live, "thread": {"tell": tell, "owners": {}}});
        fold(&card(json!([]), items, more))["rows"][0]["owner"]["name"].clone()
    };
    assert_eq!(owner(false, "started"), "API-12");
    assert_eq!(owner(true, "stopped"), "No session");
    assert_eq!(owner(true, "off"), "No session", "Auto-fix is off");
}
