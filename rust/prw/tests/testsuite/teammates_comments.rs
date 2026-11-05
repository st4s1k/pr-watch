//! A teammate's say on your PR that is on no line (a comment in the conversation, a review's own text) shows as a
//! comment like a line thread; your reply in the conversation answers only the comment it names; an approving
//! review's note your session settled with "not changed" is muted. `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{node, open_prs};
use common::server::Server;
use common::World;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn comment(id: &str, by: &str, at: &str, body: &str) -> Value {
    let kind = if by.ends_with("[bot]") { "Bot" } else { "User" };
    json!({"id": id, "url": format!("https://github.com/acme/orders/pull/167#issuecomment-{id}"),
        "createdAt": at, "body": body, "isMinimized": false, "author": {"login": by, "__typename": kind}})
}

fn review(id: &str, by: &str, state: &str, body: &str) -> Value {
    json!({"id": id, "url": format!("https://github.com/acme/orders/pull/167#pullrequestreview-{id}"),
        "state": state, "body": body, "submittedAt": "2026-11-01T10:00:00Z", "createdAt": "2026-11-01T10:00:00Z",
        "author": {"login": by, "__typename": "User"}, "commit": {"oid": "h167"}})
}

fn mine(comments: Vec<Value>, reviews: Vec<Value>) -> Value {
    node(
        167,
        "me",
        "ORD-5 Add the thing",
        json!({"comments": {"nodes": comments}, "reviews": {"nodes": reviews}}),
    )
}

fn card(server: &Server) -> Value {
    let said = server.api("GET", "/api/status", &json!({}));
    assert_eq!(said.code, 200, "{}", said.body);
    said.json()["myPrs"][0].clone()
}

fn check(w: &World) {
    let run = w.run(&[], "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn the_conversation_and_a_reviews_text_show_and_a_reply_answers_only_the_comment_it_names() {
    let w = World::new(CONFIG);
    let says = vec![
        comment("IC_1", "lena", "2026-11-01T10:00:00Z", "Rename the flag."),
        comment("IC_2", "omar", "2026-11-01T10:01:00Z", "Why a count?"),
        comment(
            "IC_3",
            "me",
            "2026-11-01T10:02:00Z",
            "> Rename the flag.\n\nDone.",
        ),
        comment(
            "IC_4",
            "ci[bot]",
            "2026-11-01T10:03:00Z",
            "Coverage fell by a lot of points.",
        ),
        comment(
            "IC_5",
            "ann",
            "2026-11-01T10:04:00Z",
            "Rebased on main 1a2b3c4: <!-- pr-watch:note -->",
        ),
    ];
    let reviews = vec![
        review(
            "R_1",
            "lena",
            "CHANGES_REQUESTED",
            "Please rename the flag and add a test for it.",
        ),
        review("R_2", "ann", "APPROVED", "LGTM"),
    ];
    open_prs(&w.s, &[(167, mine(says, reviews))]);
    check(&w);
    let server = Server::start(&w.s, &[]);
    let from = card(&server)["fromReviewers"].clone();
    let threads = from["threads"].as_array().unwrap();
    let kinds: Vec<(&str, &str)> = threads
        .iter()
        .map(|t| (t["id"].as_str().unwrap(), t["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("IC_1", "conversation"),
            ("R_1", "review"),
            ("IC_2", "conversation")
        ],
        "a bot, PR Watch's own post, a short LGTM and your own are left out: {from}"
    );
    assert_eq!(threads[0]["comments"][0]["text"], "Rename the flag.");
    assert_eq!(threads[0]["answered"], true, "your quote names the first");
    assert_eq!(threads[2]["answered"], false, "the second stays open");
    assert_eq!(from["count"], 2, "an answered one is not counted: {from}");
    server.stop();
}

#[test]
fn an_approving_reviews_note_your_session_settled_with_not_changed_is_muted() {
    let w = World::new(CONFIG);
    let note = "Looks good overall, though the name could be shorter if you like.";
    open_prs(
        &w.s,
        &[(
            167,
            mine(vec![], vec![review("R_9", "ann", "APPROVED", note)]),
        )],
    );
    check(&w);
    let server = Server::start(&w.s, &[]);
    assert_eq!(card(&server)["fromReviewers"]["count"], 1);
    let said = w.s.prw(&[
        "comment",
        "orders",
        "167",
        "R_9",
        "not changed",
        "the name is fine",
    ]);
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    check(&w);
    let after = card(&server)["fromReviewers"].clone();
    assert_eq!(after["count"], 0, "{after}");
    assert_eq!(after["threads"].as_array().unwrap().len(), 0, "{after}");
    server.stop();
}
