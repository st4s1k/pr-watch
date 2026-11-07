//! A PR's check dot says what the old app said: `none` for a PR with no checks (no dot), else `green`, `red` or
//! `running`, the words the page reads (ui/minesay). `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{node, open_prs};
use common::server::Server;
use common::ticketworld::T0;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;

fn run(name: &str, status: &str, conclusion: &str, required: bool) -> Value {
    json!({"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion,
        "startedAt": "2026-11-02T08:30:00Z", "isRequired": required})
}

fn pr(number: u32, contexts: Value) -> (u32, Value) {
    let rollup = json!({"totalCount": 1, "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": contexts}}}}]});
    (
        number,
        node(number, "me", "T", json!({ "commits": rollup })),
    )
}

#[test]
fn a_pr_with_no_checks_has_no_dot_and_the_others_keep_green_red_and_running() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let stale = run("Stale main", "COMPLETED", "SUCCESS", true);
    open_prs(
        &s,
        &[
            pr(401, json!([])),
            pr(402, json!([stale])),
            pr(403, json!([run("test", "COMPLETED", "SUCCESS", true)])),
            pr(404, json!([run("test", "COMPLETED", "FAILURE", true)])),
            pr(405, json!([run("test", "IN_PROGRESS", "", true)])),
            pr(406, json!([run("lint", "COMPLETED", "SUCCESS", false)])),
        ],
    );
    let checked = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(checked.code, 0, "{}", checked.err);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let ci = |number: u64| {
        let card = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["number"] == number);
        card.unwrap_or_else(|| panic!("no card {number}"))["ci"]["state"].clone()
    };
    let said: Vec<Value> = (401..=406).map(ci).collect();
    assert_eq!(
        said,
        [
            json!("none"),
            json!("none"),
            json!("green"),
            json!("red"),
            json!("running"),
            json!("green")
        ]
    );
}

/// GitHub's status of that name, red, as a repo's workflow posts it (and required by the branch rule).
fn red_stale_main(name: &str) -> Value {
    json!({"__typename": "StatusContext", "context": name, "state": "FAILURE",
        "description": "main moved, update this branch", "createdAt": "2026-11-02T08:00:00Z", "isRequired": true})
}

#[test]
fn a_required_red_stale_main_is_its_own_pill_and_never_a_failed_check() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let test = run("test", "COMPLETED", "FAILURE", true);
    open_prs(
        &s,
        &[
            pr(407, json!([red_stale_main("Stale main")])),
            pr(408, json!([red_stale_main("STALE main"), test])),
        ],
    );
    let checked = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(checked.code, 0, "{}", checked.err);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let card = |number: u64| {
        let found = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["number"] == number);
        found.unwrap_or_else(|| panic!("no card {number}")).clone()
    };
    let (alone, with_test) = (card(407), card(408));
    assert_eq!(alone["staleMain"]["state"], "red");
    assert_eq!(alone["ci"]["failing"], json!([]));
    assert_ne!(alone["ci"]["state"], "red");
    // a real failing check next to it is still counted, and only it
    assert_eq!(with_test["staleMain"]["state"], "red");
    let names: Vec<&Value> = with_test["ci"]["failing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row["name"])
        .collect();
    assert_eq!(names, [&json!("test")]);
    assert_eq!(with_test["ci"]["state"], "red");
}
