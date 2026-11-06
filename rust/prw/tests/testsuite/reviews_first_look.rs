//! A repo's first look starts no review, end to end: `prw check --once` runs as a program with the fake gh and the fake
//! claude. A repo added with open PRs of others starts and queues no pass; each card says "from the next push (repo
//! just added)"; a push to one of them (a new head) is read by the rules as ever, and the others keep waiting.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{check, CONFIG, T1, T1_5};
use common::World;
use serde_json::{json, Value};

/// GitHub's world: PRs 201 and 202 of others; `head` is 201's.
fn github(w: &World, head: &str) {
    let pr = |number: u32, by: &str, extra: Value| (number, node(number, by, "Fix a thing", extra));
    let prs = [
        pr(201, "ann", json!({"headRefOid": head})),
        pr(202, "bob", json!({})),
    ];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "201\n202\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

fn card(w: &World, key: &str) -> Value {
    let cards = w.s.prw(&["cards", "--json"]).json();
    let found = cards["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["key"] == key)
        .cloned();
    found.unwrap_or_else(|| panic!("no card {key}"))
}

fn reviews(w: &World) -> usize {
    w.sessions()
        .iter()
        .filter(|one| one["kind"] == "review")
        .count()
}

#[test]
fn a_repos_first_look_starts_no_review_until_the_next_push() {
    let w = World::new(CONFIG);
    w.s.first_look();
    github(&w, "h201");

    // the first check: no session, nothing in line, and the cards say why
    check(&w, T1);
    assert_eq!(reviews(&w), 0);
    for key in ["orders#201", "orders#202"] {
        let card = card(&w, key);
        assert!(card["queued"].is_null(), "{key} queued: {card}");
        assert_eq!(card["notStarted"], "from the next push (repo just added)");
    }

    // nothing new on the second check: still waiting
    check(&w, T1_5);
    assert_eq!(reviews(&w), 0);

    // a push to 201: it follows the rules now; 202 still waits
    github(&w, "h201b");
    check(&w, "2026-11-02T10:10:00Z");
    assert_eq!(reviews(&w), 1);
    assert!(card(&w, "orders#201")["notStarted"].is_null());
    assert_eq!(
        card(&w, "orders#202")["notStarted"],
        "from the next push (repo just added)"
    );
}
