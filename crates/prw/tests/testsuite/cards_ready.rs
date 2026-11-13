//! My PRs cards, the seven-point ready check (dev/specs/rust-parity.md): what waits (point 4: a draft, a wait mark, the
//! PR it is built on) is named with who must act. `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{node, open_prs};
use common::server::Server;
use common::ticketworld::T0;
use common::{World, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;
/// The same with reviews on, so a review of your own PR can be asked for.
const REVIEWS: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;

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

fn mark_of(s: &Sandbox, number: u64) -> Value {
    let server = Server::start(s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let card = status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["number"] == number)
        .unwrap_or_else(|| panic!("no card {number} in {status:#}"));
    card["wait"]["mark"].clone()
}

#[test]
fn a_wait_mark_says_who_set_it_when_and_what_it_holds() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    open_prs(
        &s,
        &[(
            403,
            node(
                403,
                "me",
                "API-12 Marked",
                json!({"headRefName": "feature/API-12-marked"}),
            ),
        )],
    );
    let now = [("PRW_NOW", T0), ("PR_WATCH_BACKGROUND", "s-7")];
    let run = s.prw_with(&now, "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let on_pr = s.prw_with(&now, "", &["wait", "orders", "403", "Lena", "the answer"]);
    assert_eq!(on_pr.code, 0, "{}{}", on_pr.out, on_pr.err);
    assert_eq!(
        mark_of(&s, 403),
        json!({"who": "Lena", "what": "the answer", "link": "", "by": "session s-7", "at": T0,
            "ticket": "API-12", "pr": "orders#403"})
    );
    let unmarked = s.prw_with(&now, "", &["unwait", "orders", "403"]);
    assert_eq!(unmarked.code, 0, "{}{}", unmarked.out, unmarked.err);
    let on_story = s.prw_with(
        &[("PRW_NOW", T0)],
        "",
        &["wait", "orders", "403", "Lena", "the answer", "--story"],
    );
    assert_eq!(on_story.code, 0, "{}{}", on_story.out, on_story.err);
    assert_eq!(
        mark_of(&s, 403),
        json!({"who": "Lena", "what": "the answer", "link": "", "by": "you", "at": T0,
            "ticket": "API-12", "pr": null})
    );
}

#[test]
fn a_your_call_from_leftover_files_names_the_menu_for_set_aside_and_keep() {
    use crate::fix::fix_start_fails::{check, dirty};
    let (w, _, _) = dirty();
    for _ in 0..3 {
        check(&w);
    }
    let server = Server::start(&w.s, &[("PRW_NOW", crate::fix::pr_fix::T10)]);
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
    use crate::rebase::rebase_unsaved::dirty_and_behind;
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

/// PR 167 of the fix world (two teammates' comments open), moved to Your call; `starts` is the note of how many fix
/// sessions PR Watch started for its job.
fn your_call_card(starts: Option<u32>) -> Value {
    use crate::fix::pr_fix::{github, prw, CONFIG as FIX_CONFIG, T0};
    use common::gitworld::{kept, remote};
    let w = common::World::new(FIX_CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let moved = w.s.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "your_call",
        "--by",
        "app",
    ]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    if let Some(count) = starts {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO serve (name, value) VALUES (?1, ?2)",
            rusqlite::params![format!("note:fixstarts:{job}"), count.to_string()],
        )
        .unwrap();
    }
    let server = Server::start(&w.s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["number"] == 167)
        .unwrap_or_else(|| panic!("no card 167 in {status:#}"))
        .clone()
}

fn call_says(card: &Value) -> String {
    let call: Vec<&Value> = card["ready"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|point| point["point"] == 7)
        .collect();
    assert_eq!(call.len(), 1, "{call:?}");
    assert!(
        call[0].get("act").is_none(),
        "no box to answer in: {call:?}"
    );
    call[0]["say"].as_str().unwrap().to_string()
}

#[test]
fn a_card_in_your_call_with_comments_open_says_the_call_once_with_the_fix_sessions_ended() {
    let card = your_call_card(Some(2));
    assert_eq!(card["state"], "your_call");
    assert_eq!(
        call_says(&card),
        "2 fix sessions ended, 2 comments still open"
    );
}

#[test]
fn the_call_row_says_one_fix_session_and_never_a_number_it_cannot_know() {
    assert_eq!(
        call_says(&your_call_card(Some(1))),
        "1 fix session ended, 2 comments still open"
    );
    assert_eq!(
        call_says(&your_call_card(None)),
        "Fix sessions ended, 2 comments still open"
    );
}

#[test]
fn the_call_row_links_the_first_open_comment_with_and_more_for_the_rest() {
    let card = your_call_card(Some(2));
    let call = card["ready"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["point"] == 7)
        .unwrap();
    assert_eq!(
        call["link"],
        json!({"text": "ANN's comment and 1 more", "url": "https://github.com/acme/orders/pull/167#t-1"}),
        "{call}"
    );
}

/// The repo's Stale main check, green: the check reads no compare for such a PR.
fn green_stale_main() -> Value {
    json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"context": "Stale main", "state": "SUCCESS", "description": "Checks run on the latest main"}
    ]}}}}]})
}

#[test]
fn a_pr_built_on_an_open_pr_names_it_with_a_green_stale_main_check() {
    let w = World::new(REVIEWS);
    let s = &w.s;
    let on_top = json!({"baseRefName": "feature/x-401", "commits": green_stale_main()});
    open_prs(
        s,
        &[
            (
                401,
                node(401, "me", "Under", json!({"commits": green_stale_main()})),
            ),
            (402, node(402, "me", "ORD-5 On top", on_top)),
        ],
    );
    for words in [&["check", "--once"][..], &["review-mine", "orders", "402"]] {
        let run = s.prw_with(&[("PRW_NOW", T0)], "", words);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let start = s.prw_with(
        &[
            ("PRW_NOW", T0),
            ("PR_WATCH_BACKGROUND", "ORD-5-orders-402-review"),
        ],
        "",
        &["review", "self-start", "orders", "402"],
    );
    assert!(
        start.out.contains("base PR: #401 is still open\n"),
        "{}{}",
        start.out,
        start.err
    );
    let server = Server::start(s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(
        missing(&status, 402),
        [("base", "Waits for #401 to merge", "#401")]
    );
    let card = &status["myPrs"].as_array().unwrap()[1];
    assert_eq!(card["staleMain"]["state"], "green", "{card}");
    assert_ne!(card["ready"]["ready"], true, "{card}");
}
