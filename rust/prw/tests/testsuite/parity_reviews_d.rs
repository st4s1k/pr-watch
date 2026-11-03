//! Parity check, part 2, the reviews group, part d: what the page reads of the review fields on the cards (Part D of
//! dev/specs/rust-parity.md): `prw serve` is run and the status field is read; the test shows what the field holds.
use crate::common;
use crate::parity_reviews::{bash, card, running, serve, status};
use crate::parity_reviews_b as private;
use crate::parity_reviews_c::{at, my_card, told, B};

use common::ghworld::{answer, node, world_for};
use common::gitworld::{picture, send};
use common::reviewsworld::{check, github, CONFIG as REVIEWS, T1, T1_5};
use common::{wait, World};
use serde_json::{json, Value};
use testkit::Sandbox;

const RULED: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "rules": [{"author": "bob", "review_level": "none"}],
    "auto_review": {"on": true, "max_lines": 100, "at_once": {"prs": 1, "mine": 1}}}"#;

fn others_world(w: &World) {
    let prs = [
        (201, node(201, "ann", "Fix a thing", json!({}))),
        (202, node(202, "bob", "Fix a thing", json!({}))),
    ];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "201\n202\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: a card of someone else's PR has level null and no levelWhy, whatever the rules say"]
fn a_card_of_anothers_pr_has_its_level_and_why_the_rule_gave_it() {
    let w = World::new(RULED);
    others_world(&w);
    check(&w, T1);
    let server = serve(&w, T1_5);
    let bob = card(&status(&server), 202);
    server.stop();
    assert_eq!(
        bob["level"], "none",
        "level {} levelWhy {}",
        bob["level"], bob["levelWhy"]
    );
    assert!(bob["levelWhy"].is_string(), "levelWhy {}", bob["levelWhy"]);
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: the private review object holds findings and text only, no head, fixed, carried or ticket"]
fn the_private_review_object_names_its_head_its_fixed_and_its_ticket() {
    let (w, remote) = private::world();
    let (_, file) = private::begin(&w, T1);
    let found = json!([private::finding("A thing", json!({}))]);
    assert_eq!(
        private::finish(
            &w,
            &file,
            &remote.head,
            json!({"findings": found, "summary": "one"})
        )
        .code,
        0
    );
    let review = private::card(&w, T1_5)["review"].clone();
    assert_eq!(review["head"], remote.head.as_str(), "{review}");
    assert_eq!(review["ticket"], "ORD-5", "{review}");
    assert!(review["fixed"].is_array(), "{review}");
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: a handed change is an item of the PR but the card's handed list stays empty"]
fn a_handed_change_is_in_the_cards_handed_list() {
    let w = told();
    assert_eq!(
        at(&w, B, &["change", "orders", "167", "use the new name"]).code,
        0
    );
    let mine = my_card(&w, B);
    assert_eq!(
        mine["handed"].as_array().map(Vec::len),
        Some(1),
        "handed {}",
        mine["handed"]
    );
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: a finding that went to you is not in the card's calls, and the debate is not in settle"]
fn a_finding_that_went_to_you_is_a_call_and_its_debate_is_in_settle() {
    let w = told();
    assert_eq!(
        at(&w, B, &["reply", "orders", "167", "f1", "Is it needed?"]).code,
        0
    );
    let debating = my_card(&w, B)["settle"].clone();
    let job = common::gitworld::kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let call = [
        "state",
        "item",
        "orders#167",
        "f1",
        "your_call",
        "--by",
        "you",
        "--job",
        &job,
    ];
    assert_eq!(at(&w, B, &call).code, 0);
    let mine = my_card(&w, B);
    assert!(debating.is_object(), "settle while debating: {debating}");
    assert_eq!(
        mine["calls"].as_array().map(Vec::len),
        Some(1),
        "calls {}",
        mine["calls"]
    );
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: a teammate's thread has no `said` record (state, posted, unsure, pushed): the page cannot say replied or unsure"]
fn a_teammates_thread_keeps_what_your_session_said_of_it() {
    let w = told();
    let said = [
        "comment",
        "orders",
        "167",
        "t-1",
        "not changed",
        "outside the ticket",
        "--reply",
        "Not in this PR.",
    ];
    assert_eq!(at(&w, B, &said).code, 0);
    let thread = my_card(&w, B)["fromReviewers"]["threads"][0].clone();
    assert_eq!(thread["said"]["state"], "not changed", "{thread}");
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: a merged PR's list has newCommits and usedBy always empty; nothing reads the branch"]
fn a_merged_pr_lists_the_pr_built_on_its_branch() {
    let w = World::new(RULED);
    let open = |extra: Value| picture("h167", extra);
    let stacked = json!({"key": "orders#168", "mine": true, "head": "h168", "base": common::gitworld::BRANCH,
        "branch": "feature/y-168", "title": "ORD-6 Add the other thing", "findings": 0, "reviews": [], "threads": []});
    send(
        &w.s,
        vec![
            open(json!({"findings": 0, "threads": [], "teammate_comments": 0})),
            stacked.clone(),
        ],
    );
    send(
        &w.s,
        vec![
            open(json!({"findings": 0, "threads": [], "teammate_comments": 0, "merged": true})),
            stacked,
        ],
    );
    let server = crate::common::server::Server::start(&w.s, &[]);
    let state = server.api("GET", "/api/status", &json!({})).json();
    server.stop();
    let one = state["merged"]["mine"][0].clone();
    assert_eq!(one["usedBy"], json!([168]), "{one}");
}

#[test]
#[ignore = "gap, item rust-parity-pause-rules: a pass cut off by the network drop is not paused in Rust, only the loop is"]
fn a_pass_cut_off_by_the_network_drop_is_paused() {
    let w = World::new(REVIEWS);
    github(&w);
    check(&w, T1);
    assert_eq!(running(&w), ["review-orders-201"]);
    w.s.prw(&[
        "send",
        "review-orders-201",
        "API Error: Unable to connect to API (ConnectionRefused)",
    ]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    w.s.world(&json!({"answers": [{"args": [], "stderr": "error connecting to api.github.com", "code": 1}]}).to_string());
    *w.now.borrow_mut() = T1_5.into();
    let _ = w.run(
        &[("PRW_ZONE_OFFSET_MINUTES", "0")],
        "",
        &["check", "--once"],
    );
    let server = serve(&w, T1_5);
    let paused = card(&status(&server), 201)["background"]["paused"].clone();
    server.stop();
    assert!(
        paused.is_string(),
        "the pass is paused by the drop: {paused}"
    );
}

#[test]
fn a_queued_pass_starts_from_the_serving_program_alone() {
    let w = World::new(&REVIEWS.replace("\"check_interval\": 0", "\"check_interval\": 60"));
    github(&w);
    let server = serve(&w, T1);
    assert!(
        wait(|| running(&w) == ["review-orders-201"]),
        "serve ticks the passes: {:?}",
        running(&w)
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-errors-panel-reports: the guard refuses a step with one line to the session, the Errors panel hears nothing"]
fn a_step_refused_to_a_background_session_is_in_the_errors_panel() {
    let s = Sandbox::new(common::PRW);
    let run = bash(&s, "gh pr merge 12");
    assert_eq!(run.code, 2, "{}", run.err);
    let errors = s.prw(&["errors", "--json"]);
    assert!(
        errors.out.contains("refused") || errors.out.contains("gh pr merge"),
        "{} {}",
        errors.out,
        errors.err
    );
}
