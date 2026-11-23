use prw_core::clock;
use serde_json::{json, Value};

use super::Did;

fn now() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

/// A finished pass as the card keeps it: three steps (one skipped) and the rows its session did.
fn finished() -> Value {
    json!({"key": "api#92", "running": false,
        "done": {
            "steps": [
                {"name": "Lock", "what": "takes the lock", "state": "done", "why": null, "actions": 2},
                {"name": "Ticket", "what": "reads the ticket", "state": "skipped", "why": "no ticket linked", "actions": null},
                {"name": "Code", "what": "reads the diff", "state": "done", "why": null, "actions": 1},
            ],
            "did": [
                ["Lock", "read `PR` metadata", "to take the lock", 2, "read"],
                ["Code", "pr-watch bookkeeping: lock", "", 1, "bookkeeping"],
                ["Code", "read `values.yaml`", "to see the defaults", 3, "read"],
            ],
            "title": "", "startedAt": "2026-11-23T11:00:00Z", "endedAt": "2026-11-23T11:06:00Z", "head": "9c5502d",
        },
        "result": {"tone": "amber", "words": "1 finding"}})
}

/// A pass that runs: its lock's steps and rows, which carry no kind.
fn running() -> Value {
    json!({"key": "api#92", "running": true,
        "done": {
            "steps": [
                {"name": "Lock", "what": "takes the lock", "state": "done", "why": null, "actions": 1},
                {"name": "Code", "what": "reads the diff", "state": "working", "why": null, "actions": null},
                {"name": "Find", "what": "looks for problems", "state": "waiting", "why": null, "actions": null},
            ],
            "did": [
                ["Lock", "read `PR` metadata", "to take the lock", 1],
                ["Code", "pr-watch bookkeeping: step moved", "", 1],
            ],
            "title": "",
        },
        "result": null})
}

fn steps(panel: &Value) -> Vec<Value> {
    panel["steps"].as_array().unwrap().clone()
}

#[test]
fn a_finished_pass_is_headed_by_its_head_when_and_how_long_it_took() {
    let panel = Did::panel(&finished(), now());
    assert_eq!(panel["title"], "What the review did");
    assert_eq!(panel["running"], false);
    let head = panel["head"].as_str().unwrap();
    assert!(head.starts_with("review of 9c5502d \u{b7} "), "{head}");
    assert!(head.ends_with(" \u{b7} 6 min"), "{head}");
    assert_eq!(panel["at"], "2026-11-23T11:06:00Z");
}

#[test]
fn a_running_pass_says_it_is_doing_not_did_and_has_no_head() {
    let panel = Did::panel(&running(), now());
    assert_eq!(panel["title"], "What the review is doing");
    assert_eq!(panel["running"], true);
    assert_eq!(panel["head"], "");
    assert_eq!(panel["at"], "");
}

#[test]
fn the_summary_counts_steps_done_skipped_and_actions_and_carries_the_result() {
    let panel = Did::panel(&finished(), now());
    assert_eq!(
        panel["summary"],
        json!(["2 steps done", "1 skipped", "3 actions"])
    );
    assert_eq!(
        panel["result"],
        json!({"tone": "amber", "words": "1 finding"})
    );
    let mut one = finished();
    one["done"]["steps"] =
        json!([{"name": "Lock", "what": "", "state": "done", "why": null, "actions": 1}]);
    assert_eq!(
        Did::panel(&one, now())["summary"],
        json!(["1 step done", "1 action"])
    );
}

#[test]
fn a_step_says_what_it_does_or_why_it_was_skipped_and_how_many_actions_it_took() {
    let panel = Did::panel(&finished(), now());
    let all = steps(&panel);
    assert_eq!(all[0]["says"], "takes the lock");
    assert_eq!(all[0]["count"], "2 actions");
    assert_eq!(
        all[1]["says"], "no ticket linked",
        "a skipped step says why"
    );
    assert_eq!(all[1]["count"], "");
    assert_eq!(all[2]["count"], "1 action");
}

#[test]
fn a_steps_rows_are_its_own_in_the_order_they_ran_with_code_marked_and_repeats_counted() {
    let panel = Did::panel(&finished(), now());
    let code = &steps(&panel)[2]["rows"];
    assert_eq!(code.as_array().unwrap().len(), 2);
    assert_eq!(
        code[1]["what"],
        json!([{"t": "read ", "code": false}, {"t": "values.yaml", "code": true}])
    );
    assert_eq!(code[1]["why"], "to see the defaults");
    assert_eq!(code[1]["count"], "\u{d7}3");
    assert_eq!(code[0]["count"], "", "once is not counted");
}

#[test]
fn the_apps_own_rows_are_marked_bookkeeping_by_their_kind_or_their_words() {
    let finished = Did::panel(&finished(), now());
    assert_eq!(steps(&finished)[2]["rows"][0]["book"], true);
    assert_eq!(steps(&finished)[2]["rows"][1]["book"], false);
    let live = Did::panel(&running(), now());
    assert_eq!(
        steps(&live)[1]["rows"][0]["book"],
        true,
        "a running pass's rows carry no kind: the words say it"
    );
}

#[test]
fn a_step_with_no_row_says_why_there_is_none() {
    let panel = Did::panel(&finished(), now());
    assert_eq!(steps(&panel)[1]["empty"], "Skipped: it did nothing here.");
    assert_eq!(steps(&panel)[0]["empty"], "");
    let live = Did::panel(&running(), now());
    assert_eq!(steps(&live)[2]["empty"], "Nothing recorded in this step.");
}

#[test]
fn it_opens_on_the_running_step_else_the_first_step_with_rows() {
    assert_eq!(Did::panel(&running(), now())["first"], 1);
    let mut late = finished();
    late["done"]["did"] = json!([["Code", "read `a.rs`", "", 1, "read"]]);
    assert_eq!(Did::panel(&late, now())["first"], 2);
    assert_eq!(Did::panel(&finished(), now())["first"], 0);
}

#[test]
fn a_run_with_no_steps_says_none_were_kept() {
    let mut none = finished();
    none["done"]["steps"] = json!([]);
    let panel = Did::panel(&none, now());
    assert_eq!(panel["none"], "No steps were kept for this run.");
    assert_eq!(Did::panel(&finished(), now())["none"], "");
}
