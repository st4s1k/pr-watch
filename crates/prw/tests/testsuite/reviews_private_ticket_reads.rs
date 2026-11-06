//! My tickets in prw, part 8, end to end: what the private review of your PR reads of its ticket. `prw` runs as a
//! program with the fake gh, the fake claude and a fake Jira. Two scenarios: (1) the review's start names your rules of
//! the repo the ticket's session worked in (never a rule for another repo) and the story's decisions with their whole
//! text, and a decision added after the review makes it out of date; (2) a review's "against" verdict is asked of the
//! architect on the ticket once, blocks the card, and the architect's answer is a decision that settles the old one,
//! which the next review no longer reads.
use crate::common;

use common::ticketworld::{check, github, post, row_in, say, serve, setup_with_remote, ticket};
use common::wait;
use serde_json::{json, Value};

const REVIEW: &str = "review-ORD-5-orders-167";
const LINK: &str = "https://chat.example.test/thread/7";
const ADR: &str = "https://arch.example.test/adr/7";
const FLAG: &str = "Ship the thing behind a flag.\nA flag per tenant.";
const T1: &str = "2026-11-02T09:05:00Z";
const T2: &str = "2026-11-02T09:10:00Z";

/// Your rules: one for every repo, one for ops only.
fn rules(w: &common::World) {
    let dir = w.s.state().join("instructions");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "titles"},
            {"id": 2, "where": "ops", "kind": "text", "value": "ops-only"}]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("titles.md"),
        "Titles are [KEY] then the Jira title\n",
    )
    .unwrap();
    std::fs::write(dir.join("ops-only.md"), "Ops runs a canary first\n").unwrap();
}

/// Review now, the session's start and its end with these verdicts on the decisions; returns the start's words.
fn round(w: &common::World, server: &common::server::Server, verdicts: Value) -> String {
    let said = post(
        server,
        "/api/action",
        &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
    );
    assert_eq!(said["ok"], true, "{said}");
    let start = say(
        w,
        (REVIEW, "rev"),
        &["review", "self-start", "orders", "167"],
    );
    assert_eq!(start.code, 0, "{}", start.err);
    let line = |name: &str| {
        start
            .out
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .unwrap_or_else(|| panic!("{name} in {}", start.out))
            .to_string()
    };
    let (file, head) = (line("findings file: "), line("head: "));
    std::fs::write(
        &file,
        json!({"head": head, "summary": "fine", "findings": [], "decisions": verdicts}).to_string(),
    )
    .unwrap();
    let end = say(
        w,
        (REVIEW, "rev"),
        &["review", "self-end", "orders", "167", "--file", &file],
    );
    assert_eq!(end.code, 0, "{}", end.err);
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(
        wait(|| w.session(REVIEW).is_none()),
        "the review's host ended"
    );
    start.out
}

/// The ticket ORD-5 started in orders, and your PR 167 of it open.
fn world() -> (common::World, common::server::Server) {
    let (w, _jira, _remote) = setup_with_remote(&[ticket("ORD-5", "Add the thing to orders")]);
    rules(&w);
    let server = serve(&w, "rev");
    let started = post(&server, "/api/tickets/start", &json!({"key": "ORD-5"}));
    assert_eq!(started["ok"], true, "{started}");
    github(&w, &[(167, "ORD-5", "open")]);
    check(&w, T1);
    (w, server)
}

fn decide(server: &common::server::Server, text: &str) -> Value {
    let added = post(
        server,
        "/api/tickets/decision",
        &json!({"key": "ORD-5", "text": text, "link": LINK}),
    );
    assert_eq!(added["ok"], true, "{added}");
    added
}

fn card(server: &common::server::Server) -> Value {
    server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone()
}

fn questions(server: &common::server::Server) -> Vec<Value> {
    let tab = server
        .get(&format!("/api/tickets?t={}", server.token))
        .json();
    tab["questions"].as_array().unwrap().clone()
}

#[test]
fn the_private_review_reads_your_rules_and_the_storys_decisions_and_goes_out_of_date_on_a_new_one()
{
    let (w, server) = world();

    // no decision yet: the rules of every repo are read, one for another repo is not, there is no decisions block
    let first = round(&w, &server, json!([]));
    assert!(
        first.contains("ticket's rules:") && first.contains("Titles are [KEY] then the Jira title"),
        "{first}"
    );
    assert!(!first.contains("Ops runs a canary first"), "{first}");
    assert!(!first.contains("the story's decisions:"), "{first}");

    // a decision of the story: read with its date, link and whole text
    decide(&server, FLAG);
    let second = round(&w, &server, json!([{"id": "d1", "verdict": "agree"}]));
    assert!(second.contains("the story's decisions:"), "{second}");
    assert!(
        second.contains("decision d1 of 2026-") && second.contains(LINK),
        "{second}"
    );
    assert!(
        second.contains("  A flag per tenant."),
        "the whole text: {second}"
    );
    check(&w, T2);
    assert_eq!(
        card(&server)["changedSince"],
        Value::Null,
        "{}",
        card(&server)
    );

    // one added after the review is read: the review is out of date until the next one
    decide(&server, "Tenants opt in");
    check(&w, T2);
    let now = card(&server);
    assert_eq!(now["changedSince"], "ORD-5's decisions changed", "{now}");
    assert_eq!(now["current"], false, "the head is not reviewed any more");
    let third = round(&w, &server, json!([]));
    assert!(
        third.contains("decision d2") && third.contains("Tenants opt in"),
        "{third}"
    );
    assert_eq!(card(&server)["changedSince"], Value::Null);
    server.stop();
}

#[test]
fn an_against_verdict_is_asked_of_the_architect_once_and_the_answer_settles_the_decision() {
    let (w, server) = world();
    decide(&server, FLAG);
    let against = json!([{"id": "d1", "verdict": "against",
        "says": "The architecture removed the flag. Tenants all share it.", "link": ADR}]);

    // an agree asks nobody; an against asks the architect, on the ticket, and holds the merge
    round(&w, &server, json!([{"id": "d1", "verdict": "agree"}]));
    assert!(questions(&server).is_empty());
    round(&w, &server, against.clone());
    let asked = questions(&server);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["for"], "architect");
    assert_eq!(asked[0]["key"], "ORD-5");
    assert_eq!(asked[0]["decision"], "d1");
    assert_eq!(asked[0]["pr"], "orders#167");
    assert_eq!(asked[0]["parts"]["rules"][0]["link"], ADR);
    assert!(
        asked[0]["parts"]["title"]
            .as_str()
            .unwrap()
            .starts_with("Architecture now says The architecture removed the flag"),
        "{asked:?}"
    );
    let points = card(&server)["review"].to_string() + &card(&server)["ready"].to_string();
    assert!(points.contains("Waits for a decision"), "{points}");

    // the same verdict again asks nothing more
    round(&w, &server, against.clone());
    assert_eq!(questions(&server).len(), 1);

    // the architect's answer is a decision that settles d1: the next review reads it alone
    let answered = post(
        &server,
        "/api/tickets/question",
        &json!({"key": "ORD-5", "id": "q1", "text": "The architecture holds: no flag", "link": ADR}),
    );
    assert_eq!(answered["ok"], true, "{answered}");
    let kept = row_in(&answered["answer"], "ORD-5")["side"]["decisions"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(kept.len(), 1, "d1 no longer stands: {kept:?}");
    assert_eq!(kept[0]["text"], "The architecture holds: no flag");
    assert_eq!(kept[0]["settles"], "d1");
    let next = round(&w, &server, json!([]));
    assert!(
        next.contains("decision d2") && !next.contains("A flag per tenant."),
        "{next}"
    );
    server.stop();
}
