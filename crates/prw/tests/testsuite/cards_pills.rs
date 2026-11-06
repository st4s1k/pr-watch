//! My PRs cards, the pills and lines the old card had (dev/specs/rust-parity.md): the Base moved pill, the link on
//! Changes requested and the commit count, from the facts GitHub gives. `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{answer, node, open_prs, open_prs_with};
use common::server::Server;
use common::ticketworld::T0;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;

fn rollup(contexts: Value) -> Value {
    json!({"totalCount": 2, "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": contexts}}}}]})
}

fn cards(prs: &[(u32, Value)]) -> Value {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    open_prs(&s, prs);
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    server.api("GET", "/api/status", &json!({})).json()
}

fn card(status: &Value, number: u64) -> &Value {
    status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["number"] == number)
        .unwrap_or_else(|| panic!("no card {number} in {status:#}"))
}

fn review(id: &str, by: &str, state: &str) -> Value {
    json!({"author": {"login": by}, "state": state, "url": format!("https://github.com/acme/orders/pull/301#pullrequestreview-{id}"),
        "commit": {"oid": "h301"}})
}

#[test]
fn a_card_has_the_stale_main_pill_the_changes_link_and_the_commit_count() {
    let red = json!({"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE",
        "description": "Base moved: update the branch", "createdAt": "2026-11-02T08:00:00Z", "isRequired": false});
    let green = json!({"__typename": "CheckRun", "name": "stale main", "status": "COMPLETED", "conclusion": "SUCCESS",
        "startedAt": "2026-11-02T08:30:00Z", "isRequired": false});
    let reviews = json!({"nodes": [review("1", "lena", "CHANGES_REQUESTED"), review("2", "omar", "COMMENTED")]});
    let status = cards(&[
        (
            301,
            node(
                301,
                "me",
                "Red",
                json!({"commits": rollup(json!([red])), "reviews": reviews}),
            ),
        ),
        (
            302,
            node(
                302,
                "me",
                "Green",
                json!({"commits": rollup(json!([green]))}),
            ),
        ),
        (
            303,
            node(
                303,
                "me",
                "None",
                json!({"commits": {"totalCount": 1, "nodes": []}}),
            ),
        ),
    ]);
    let (red, green, quiet) = (card(&status, 301), card(&status, 302), card(&status, 303));
    assert_eq!(
        red["staleMain"],
        json!({"state": "red", "text": "Base moved: update the branch", "at": "2026-11-02T08:00:00Z"})
    );
    assert_eq!(green["staleMain"]["state"], "green");
    assert_eq!(quiet["staleMain"], Value::Null);
    assert_eq!(
        red["changesUrl"],
        "https://github.com/acme/orders/pull/301#pullrequestreview-1"
    );
    assert_eq!(green["changesUrl"], Value::Null);
    assert_eq!(
        (red["commits"].clone(), quiet["commits"].clone()),
        (json!(2), json!(1))
    );
}

fn ran(names: &[&str]) -> Value {
    let contexts: Vec<Value> = names
        .iter()
        .map(|name| json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED", "conclusion": "SUCCESS",
            "startedAt": "2026-11-02T08:30:00Z", "isRequired": false}))
        .collect();
    rollup(json!(contexts))
}

#[test]
fn a_card_has_its_ticket_from_the_description_what_it_lacks_of_main_and_the_checks_it_never_ran() {
    let compare = |head: &str, behind: u32| {
        answer(
            &[
                "api",
                &format!("repos/acme/orders/compare/mainsha1234...{head}?per_page=1"),
            ],
            &[],
            json!({"behind": behind, "base": "abcdef1234"}).to_string(),
        )
    };
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    open_prs_with(
        &s,
        &[
            (
                301,
                node(
                    301,
                    "me",
                    "No key here",
                    json!({"body": "Relates to ORD-77, see there", "mergeStateStatus": "BEHIND"}),
                ),
            ),
            (
                302,
                node(
                    302,
                    "me",
                    "Blocked",
                    json!({"mergeStateStatus": "BLOCKED", "commits": ran(&["build"])}),
                ),
            ),
            (
                303,
                node(
                    303,
                    "ann",
                    "Other",
                    json!({"commits": ran(&["build", "e2e", "Stale main"])}),
                ),
            ),
        ],
        vec![
            answer(
                &["api", "repos/acme/orders/branches/main"],
                &[],
                "mainsha1234\n".into(),
            ),
            compare("h301", 3),
            compare("h302", 0),
        ],
    );
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let (behind, blocked) = (card(&status, 301), card(&status, 302));
    assert_eq!(behind["ticket"], "ORD-77");
    assert_eq!(
        behind["behindMain"],
        json!({"branch": "main", "main": "mainsha", "forked": "abcdef1", "behind": 3, "pr": null, "conflicts": false})
    );
    assert_eq!(blocked["behindMain"], Value::Null);
    assert_eq!(blocked["mergeState"], "BLOCKED");
    assert_eq!(blocked["missingChecks"], json!(["e2e"]));
}
