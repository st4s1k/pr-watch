//! My PRs cards, the seven-point ready check (dev/specs/rust-parity.md): what waits (point 4: a draft, a wait mark, the
//! PR it is built on) is named with who must act. `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{node, open_prs};
use common::server::Server;
use common::ticketworld::T0;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;

fn missing(status: &Value, number: u64) -> Vec<(&str, &str, &str)> {
    let card = status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["number"] == number)
        .unwrap_or_else(|| panic!("no card {number} in {status:#}"));
    card["ready"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|point| point["point"] == 4)
        .map(|point| {
            (
                point["kind"].as_str().unwrap(),
                point["say"].as_str().unwrap(),
                point["owner"].as_str().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_draft_a_wait_mark_and_the_pr_it_is_built_on_are_the_fourth_point_with_who_must_act() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    open_prs(
        &s,
        &[
            (401, node(401, "me", "Draft", json!({"isDraft": true}))),
            (
                402,
                node(402, "me", "On top", json!({"baseRefName": "feature/x-401"})),
            ),
            (403, node(403, "me", "Marked", json!({}))),
            (404, node(404, "me", "Free", json!({}))),
        ],
    );
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let mark = s.prw_with(
        &[("PRW_NOW", T0)],
        "",
        &["wait", "orders", "403", "Lena", "the answer"],
    );
    assert_eq!(mark.code, 0, "{}{}", mark.out, mark.err);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(
        missing(&status, 401),
        [("draft", "It is a draft · you", "you")]
    );
    assert_eq!(
        missing(&status, 402),
        [("base", "Waits for #401 to merge", "#401")]
    );
    assert_eq!(missing(&status, 403), [("wait", "Waits for Lena", "Lena")]);
    assert!(missing(&status, 404).is_empty());
}

#[test]
fn a_your_call_from_leftover_files_names_the_menu_for_set_aside_and_keep() {
    use crate::fix_start_fails::{check, dirty};
    let (w, _, _) = dirty();
    for _ in 0..3 {
        check(&w);
    }
    let server = Server::start(&w.s, &[("PRW_NOW", crate::pr_fix::T10)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let card = status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["number"] == 167)
        .unwrap_or_else(|| panic!("no card 167 in {status:#}"));
    let call: Vec<&Value> = card["ready"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|point| point["point"] == 7)
        .collect();
    assert_eq!(call.len(), 1, "{call:?}");
    assert_eq!(call[0]["say"], "Leftover files block the fix");
    assert_eq!(call[0]["act"], "Set aside or Keep, in the ⋯ menu");
    assert_eq!(call[0]["owner"], "you");
}

#[test]
fn a_stopped_rebase_from_leftover_files_names_the_same_menu() {
    use crate::rebase_unsaved::dirty_and_behind;
    let (s, _) = dirty_and_behind();
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    let server = Server::start(&s, &[]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let card = status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["number"] == 167)
        .unwrap_or_else(|| panic!("no card 167 in {status:#}"));
    let call: Vec<&Value> = card["ready"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|point| point["point"] == 7)
        .collect();
    assert_eq!(call.len(), 1, "{call:?}");
    assert_eq!(call[0]["say"], "Leftover files block the rebase");
    assert_eq!(call[0]["act"], "Set aside or Keep, in the ⋯ menu");
    assert_eq!(call[0]["owner"], "you");
}
