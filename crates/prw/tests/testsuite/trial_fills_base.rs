//! The trial merge fills the picture's base head, how far behind and the fork point, so a PR behind main is drawn with
//! Rebase now even when the repo's Stale main check is green (the old red-check read was the only one to fill them).
use crate::common;

use common::ghworld::{mine, open_prs};
use common::gitworld::{git, remote, BRANCH};
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

/// The card of #167 after one check, its Stale main check green.
fn card(behind: bool) -> (Value, String, String) {
    let s = Sandbox::new(PRW);
    s.config(OFF);
    let remote = remote(&s);
    let main = if behind {
        remote.main_moves(&s, "c.txt", "from main\n")
    } else {
        remote.head_of(&s, "main")
    };
    let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
    node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"] = json!([{"context": "Stale main", "state": "SUCCESS", "description": "Checks run on the latest main"}]);
    open_prs(&s, &[(number, node)]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&s, &[]);
    let cards = server.api("GET", "/api/status", &json!({})).json();
    let card = cards["myPrs"][0].clone();
    let fork = if behind {
        git(
            &s,
            &remote.dir,
            &["rev-parse", "--short=7", &format!("{main}^")],
        )
    } else {
        String::new()
    };
    (card, main, fork)
}

#[test]
fn a_pr_behind_main_with_a_green_stale_main_check_gets_the_base_head_how_far_and_the_fork() {
    let (card, main, fork) = card(true);
    let behind = &card["behindMain"];
    assert_eq!(behind["main"], main[..7], "{card}");
    assert_eq!(behind["behind"], 1, "{card}");
    assert_eq!(behind["forked"], fork, "{card}");
}

#[test]
fn a_pr_not_behind_main_keeps_the_three_empty() {
    let (card, _, _) = card(false);
    assert_eq!(card["behindMain"], Value::Null, "{card}");
}
