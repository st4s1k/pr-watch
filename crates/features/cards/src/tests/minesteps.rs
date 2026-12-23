use crate::minesteps::MineSteps;
use prw_types::clock;
use serde_json::{json, Value};

const NOW: &str = "2026-11-02T10:00:00Z";
const REVIEWED: &str = "2026-11-02T09:22:00Z";

fn steps(pr: &Value) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    MineSteps::json(pr, clock::parse(NOW).unwrap())
}

fn reviewed(findings: Value, more: Value) -> Value {
    let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
        "review": {"reviewedAt": REVIEWED}});
    pr["review"]["findings"] = findings;
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            pr[key] = value;
        }
    }
    pr
}

fn two_open() -> Value {
    json!([{"id": "f1"}, {"id": "f2"}])
}

fn said(steps: &Value, name: &str) -> (String, String) {
    let step = steps
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["name"] == name)
        .unwrap_or_else(|| panic!("no step {name}: {steps:#}"));
    let (state, fact) = (step["state"].as_str(), step["fact"].as_str());
    (state.unwrap().to_string(), fact.unwrap().to_string())
}

fn step<'a>(steps: &'a Value, name: &str) -> &'a Value {
    steps
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["name"] == name)
        .unwrap()
}

fn pair(state: &str, fact: &str) -> (String, String) {
    (state.to_string(), fact.to_string())
}

#[test]
fn fix_says_idle_with_its_clock() {
    let owner = json!({"kind": "idle", "who": "API-12", "since": "2026-11-02T09:49:00Z"});
    let pr = reviewed(two_open(), json!({"thread": {"owners": {"f1": owner}}}));
    let steps = steps(&pr);
    assert_eq!(said(&steps, "Fix"), pair("waits", "0 of 2 · idle 11 min"));
    assert_eq!(step(&steps, "Fix")["since"], "2026-11-02T09:49:00Z");
}

#[test]
fn a_fix_session_that_waits_for_a_build_is_at_work_and_says_whose_build() {
    let owner = json!({"kind": "on it", "who": "API-12", "since": "2026-11-02T09:41:00Z"});
    let words = "Waits for the build of API-7-orders, 19 min";
    let live = json!([{"fix": true, "who": "API-12", "name": "Fixing", "busy": true,
        "doing": words, "now": "", "nowSince": null, "said": ""}]);
    let pr = reviewed(
        two_open(),
        json!({"thread": {"owners": {"f1": owner}}, "live": live}),
    );
    let steps = steps(&pr);
    assert_eq!(said(&steps, "Fix"), pair("run", "0 of 2 · on it 19 min"));
    assert_eq!(step(&steps, "Fix")["doing"], words);
    assert_eq!(step(&steps, "Fix")["doingClock"], "");
}

#[test]
fn fix_counts_settled_teammate_comments() {
    let fix = |findings: Value, resolved: [bool; 2]| {
        let threads = json!([
            {"id": "c1", "label": "a", "resolved": resolved[0]},
            {"id": "c2", "label": "b", "resolved": resolved[1]}
        ]);
        let pr = reviewed(findings, json!({"fromReviewers": {"threads": threads}}));
        said(&steps(&pr), "Fix")
    };
    let marked = json!([{"id": "f1", "mark": "fixed"}]);
    assert_eq!(fix(json!([]), [false, true]), pair("you", "1 of 2 · yours"));
    assert_eq!(fix(json!([]), [true, true]), pair("done", "2 settled"));
    assert_eq!(
        fix(marked.clone(), [false, true]),
        pair("you", "2 of 3 · yours")
    );
    assert_eq!(fix(marked, [true, true]), pair("done", "3 settled"));
    let none = reviewed(json!([]), json!({}));
    assert_eq!(said(&steps(&none), "Fix"), pair("done", "nothing to fix"));
}

#[test]
fn while_the_check_session_fixes_push_and_merge_wait_for_their_default() {
    let pr = reviewed(
        json!([]),
        json!({"state": "check_failing", "ci": {"state": "red", "failing": [{"name": "test", "required": true}]},
            "live": [{"fix": true}],
            "ready": {"line": {"items": [{"kind": "check", "say": "test failed · you", "owner": "you"}]}}}),
    );
    let s = steps(&pr);
    assert_eq!(said(&s, "Fix"), pair("run", "fixing test"));
    assert_eq!(said(&s, "Push"), pair("wait", "after the fixes"));
    assert_eq!(said(&s, "Merge"), pair("wait", "after the push"));
}

#[test]
fn fix_runs_in_check_failing_at_a_head_nobody_reviewed() {
    let pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
        "state": "check_failing", "ci": {"state": "red", "failing": [{"name": "test", "required": true}]},
        "live": [{"fix": true}]});
    let s = steps(&pr);
    assert_eq!(said(&s, "Fix"), pair("run", "fixing test"));
    assert_eq!(said(&s, "Merge"), pair("wait", "after the push"));
}

#[test]
fn fix_does_not_run_in_check_failing_while_no_check_session_works() {
    let pr = reviewed(
        json!([]),
        json!({"state": "check_failing", "ci": {"state": "red", "failing": [{"name": "test", "required": true}]}}),
    );
    assert_eq!(said(&steps(&pr), "Fix"), pair("wait", "no session at work"));
}

#[test]
fn a_running_review_leaves_the_steps_after_it_waiting() {
    let running = json!({"repo": "orders", "number": 12,
        "background": {"phase": "reviewing", "startedAt": REVIEWED}});
    let s = steps(&running.clone());
    assert_eq!(said(&s, "Review"), pair("run", "since 09:22"));
    assert_eq!(said(&s, "Fix"), pair("wait", "after the review"));
    assert_eq!(said(&s, "Push"), pair("wait", "after the fixes"));
    let mut paused = running;
    paused["background"]["paused"] = json!("2026-11-02T09:30:00Z");
    assert_eq!(said(&steps(&paused), "Review"), pair("wait", "paused"));
    let new = json!({"repo": "orders", "number": 12, "review": {"findings": []}});
    assert_eq!(said(&steps(&new), "Review"), pair("wait", "new push"));
    let none = json!({"repo": "orders", "number": 12});
    assert_eq!(said(&steps(&none), "Review"), pair("wait", "not yet"));
}

#[test]
fn fix_says_who_has_the_open_items() {
    let owners = |owner: Value| reviewed(two_open(), json!({"thread": {"owners": owner}}));
    let stuck = owners(json!({"f1": {"kind": "stuck", "since": REVIEWED, "who": "API-12"}}));
    assert_eq!(said(&steps(&stuck), "Fix"), pair("stuck", "0 of 2 · stuck"));

    let on_it = owners(json!({"f1": {"kind": "on it", "since": "2026-11-02T09:57:00Z"}}));
    let s = steps(&on_it);
    assert_eq!(said(&s, "Fix"), pair("run", "0 of 2 · on it 3 min"));
    let fix = step(&s, "Fix");
    assert_eq!(
        (&fix["lead"], &fix["clock"], &fix["since"]),
        (
            &json!("0 of 2 · on it "),
            &json!("3 min"),
            &json!("2026-11-02T09:57:00Z")
        )
    );

    let told = reviewed(
        two_open(),
        json!({"thread": {"owners": {}, "tell": {"state": "telling", "name": "API-12-orders",
            "session": "API-12-orders", "told": {"status": "told", "at": REVIEWED}}}}),
    );
    let s = steps(&told);
    assert_eq!(said(&s, "Fix"), pair("run", "0 of 2 · with API-12"));
    assert_eq!(step(&s, "Fix")["lead"], "0 of 2 · with ");

    let nobody = reviewed(two_open(), json!({}));
    assert_eq!(said(&steps(&nobody), "Fix"), pair("you", "0 of 2 · yours"));
    let stray = reviewed(
        two_open(),
        json!({"thread": {"tell": {"state": "none", "startsAt": "2026-11-02T10:07:00Z"}}}),
    );
    assert_eq!(
        said(&steps(&stray), "Fix"),
        pair("you", "0 of 2 · yours"),
        "a stray startsAt puts no \"starts at\" in the Fix step"
    );
    let check = owners(json!({"check:lint": {"kind": "stuck", "since": REVIEWED}}));
    assert_eq!(
        said(&steps(&check), "Fix"),
        pair("you", "0 of 2 · yours"),
        "a check's owner is not an item's"
    );
}

#[test]
fn push_says_staged_fixes_and_auto_push() {
    let staged = |more: Value| reviewed(json!([{"id": "f1", "mark": "fixed locally"}]), more);
    assert_eq!(
        said(&steps(&staged(json!({}))), "Push"),
        pair("you", "yours to push")
    );
    let auto = staged(json!({"autoFix": {"on": true}, "fixPush": {"on": true}}));
    assert_eq!(said(&steps(&auto), "Push"), pair("run", "Auto-push"));
    let held = staged(json!({"fixPush": {"line": {"needs": true}}}));
    assert_eq!(said(&steps(&held), "Push"), pair("you", "held"));

    let line = json!({"sha": "abcdef0123", "ids": ["f1", "f2"], "others": []});
    let pushed = reviewed(
        json!([{"id": "f1", "mark": "done"}]),
        json!({"fixPush": {"line": line}}),
    );
    let s = steps(&pushed);
    assert_eq!(said(&s, "Push"), pair("done", "pushed abcdef0"));
    assert_eq!(
        step(&s, "Push")["label"],
        "Push: done, pushed abcdef0 · fixed 2"
    );
    let other = reviewed(
        json!([{"id": "f1", "mark": "done"}]),
        json!({"fixPush": {"line": {"sha": "9999999", "ids": ["f1"]}}}),
    );
    assert_eq!(
        step(&steps(&other), "Push")["label"],
        "Push: done, pushed abcdef0",
        "another head's push"
    );
}

#[test]
fn an_open_conflict_with_nothing_staged_is_not_ready_and_does_not_light_push() {
    let open = |more: Value| {
        let mut more = more;
        more["behindMain"] = json!({"conflicts": true});
        more["autoFix"] = json!({"on": true});
        more["fixPush"] = json!({"on": true});
        reviewed(json!([{"id": "f1", "mark": "fixed locally"}]), more)
    };
    let waiting = open(json!({}));
    assert_eq!(
        said(&steps(&waiting.clone()), "Push"),
        pair("wait", "Auto-push")
    );
    assert_eq!(
        crate::minestate::MineState::of(
            &waiting,
            &crate::pageheader::PageHeader::default(),
            clock::parse(NOW).unwrap()
        )
        .json()["word"],
        "Not ready · 1 left"
    );
    let staged = open(json!({"staged": true}));
    assert_eq!(said(&steps(&staged), "Push"), pair("run", "Auto-push"));
}

#[test]
fn merge_says_the_first_open_point_else_what_it_waits_for() {
    let item =
        |kind: &str, say: &str, owner: &str| json!({"kind": kind, "say": say, "owner": owner});
    let ready = |items: Value| reviewed(json!([]), json!({"ready": {"line": {"items": items}}}));
    let asks = ready(json!([item("findings", "2 findings · API-12", "API-12")]));
    assert_eq!(said(&steps(&asks), "Merge"), pair("waits", "2 findings"));
    let base = ready(json!([item("base", "waits for #109 to merge", "#109")]));
    assert_eq!(said(&steps(&base), "Merge"), pair("waits", "after #109"));
    let fixed = ready(json!([item("fixed", "3 fixed · PAY-1", "PAY-1")]));
    assert_eq!(said(&steps(&fixed), "Merge").1, "3 fixed");
    let yours = ready(json!([item("draft", "It is a draft", "you")]));
    assert_eq!(said(&steps(&yours), "Merge"), pair("you", "It is a draft"));

    let approval = steps(&reviewed(json!([]), json!({})));
    assert_eq!(said(&approval, "Merge"), pair("waits", "an approval"));
    assert_eq!(step(&approval, "Merge")["life"], "waiting");

    let approved = |more: Value| {
        let mut pr = reviewed(json!([]), json!({"reviewDecision": "APPROVED"}));
        pr["merge"] = more;
        pr
    };
    let next = approved(json!({"kind": "ready", "text": "merges when green"}));
    assert_eq!(said(&steps(&next), "Merge"), pair("run", "merges next"));
    let none = reviewed(json!([]), json!({"reviewDecision": "APPROVED"}));
    assert_eq!(said(&steps(&none), "Merge"), pair("you", "yours to merge"));
    let link = "https://github.com/acme/orders/pull/12";
    let yours = approved(json!({"kind": "merge-you", "text": "Merge on GitHub ↗", "url": link}));
    let yours = steps(&yours);
    assert_eq!(said(&yours, "Merge"), pair("you", "Merge on GitHub ↗"));
    assert_eq!(step(&yours, "Merge")["url"], link);
    let red = reviewed(
        json!([]),
        json!({"reviewDecision": "APPROVED", "ci": {"state": "red"}}),
    );
    assert_eq!(said(&steps(&red), "Merge"), pair("you", "the check"));
}

#[test]
fn a_fix_session_at_work_breathes_with_its_words() {
    let at_work = |busy: bool| {
        reviewed(
            two_open(),
            json!({"thread": {"owners": {"f1": {"kind": "on it", "since": REVIEWED}}},
                "live": [{"fix": true, "who": "API-12-api-221-fix", "name": "Fixing",
                "busy": busy, "now": "running tests", "said": "The retry cap holds on 504 now.",
                "nowSince": "2026-11-02T09:58:00Z"}]}),
        )
    };
    let s = steps(&at_work(true));
    let fix = step(&s, "Fix");
    assert_eq!(
        (
            &fix["life"],
            &fix["doing"],
            &fix["doingSince"],
            &fix["doingClock"],
            &fix["said"],
            &fix["session"],
        ),
        (
            &json!("active"),
            &json!("running tests"),
            &json!("2026-11-02T09:58:00Z"),
            &json!("2 min"),
            &json!("The retry cap holds on 504 now."),
            &json!("API-12-api-221-fix"),
        )
    );
    assert!(fix["label"]
        .as_str()
        .unwrap()
        .ends_with(", running tests · 2 min"));
    let idle = steps(&at_work(false));
    assert_eq!(
        (
            &step(&idle, "Fix")["life"],
            &step(&idle, "Fix")["doing"],
            &step(&idle, "Fix")["said"],
            &step(&idle, "Fix")["session"],
        ),
        (&json!(""), &json!(""), &json!(""), &json!(""))
    );
}

#[test]
fn fix_counts_only_findings_that_hold() {
    let old = json!([{"id": "f1", "existing": true}, {"id": "f2", "existing": true}]);
    let steps = steps(&reviewed(old, json!({})));
    assert_eq!(said(&steps, "Fix"), pair("done", "nothing to fix"));
}

#[test]
fn fix_names_pr_watch_while_auto_fix_moves() {
    let pr = reviewed(json!([{"id": "f1"}]), json!({"autoFix": {"on": true}}));
    assert_eq!(
        said(&steps(&pr), "Fix"),
        pair("wait", "0 of 1 · PR Watch starts a session")
    );
}

#[test]
fn the_header_the_review_step_and_the_list_count_the_same_findings() {
    let pr = reviewed(
        json!([{"id": "f1"}, {"id": "f2", "existing": true}, {"id": "f3", "mark": "not relevant"}]),
        json!({}),
    );
    let now = clock::parse(NOW).unwrap();
    assert_eq!(said(&steps(&pr), "Review"), pair("done", "09:22 · 2 found"));
    let header =
        crate::minestate::MineState::of(&pr, &crate::pageheader::PageHeader::default(), now).json();
    assert_eq!(header["word"], "2 findings · 1 already there");
    assert_eq!(crate::minefold::MineFold::review_rows(&pr, now).len(), 2);

    let mut stale = pr;
    stale["current"] = json!(false);
    assert_eq!(said(&steps(&stale), "Review"), pair("wait", "new push"));
    let header =
        crate::minestate::MineState::of(&stale, &crate::pageheader::PageHeader::default(), now)
            .json();
    assert_eq!(header["word"], "Not reviewed yet");
    assert_eq!(crate::minefold::MineFold::review_rows(&stale, now).len(), 0);
}

#[test]
fn review_says_all_handled_when_every_finding_has_a_mark() {
    let pr = reviewed(json!([{"id": "f1", "mark": "done"}]), json!({}));
    assert_eq!(
        said(&steps(&pr), "Review"),
        pair("done", "09:22 · all handled")
    );
}

fn fix_of(stored: &crate::stored::Stored) -> Value {
    let steps = steps(&stored.shown());
    step(&steps, "Fix").clone()
}

fn with_change(state: &[prw_pr::item::ItemEvent], said: &str) -> crate::stored::Stored {
    let mut stored = crate::stored::Stored::new();
    stored
        .own_pr(&[prw_pr::pr::Pr::InReview], crate::stored::ready())
        .item("change", "rename-column", state, said);
    stored
}

#[test]
fn fix_is_not_done_while_a_handed_change_is_open() {
    let stored = with_change(&[], "");
    let fix = fix_of(&stored);
    assert_ne!(fix["state"], "done", "{fix}");
    assert!(fix["fact"].as_str().unwrap().starts_with("0 of 1"), "{fix}");
}

#[test]
fn fix_is_done_with_no_note_of_it_once_the_handed_change_is_done() {
    use prw_pr::item::ItemEvent::MarkDone;
    let stored = with_change(&[MarkDone], "renamed");
    let fix = fix_of(&stored);
    assert_eq!(fix["state"], "done", "{fix}");
    assert_eq!(fix["fact"], "nothing to fix", "{fix}");
}

#[test]
fn a_change_riding_an_open_finding_is_counted_once() {
    let mut stored = with_change(&[], "");
    stored
        .item("finding", "f1", &[], "")
        .ride("rename-column", "f1");
    let fix = fix_of(&stored);
    assert!(fix["fact"].as_str().unwrap().starts_with("0 of 1"), "{fix}");
}
