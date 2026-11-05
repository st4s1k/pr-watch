//! A handed change that moves the branch ("... onto <sha>") needs no answer once a newer change is handed or the PR's
//! head is the commit it names: the card shows it closed, "replaced by h3" or "done in <sha>", and it no longer holds
//! the PR in Fixing. `prw` runs as a program with the fake gh (spec dev/specs/rust-parity.md, the `handed` rows).
use crate::common;
use crate::parity_reviews_c::{at, my_card, thread, told_on, B};

use common::ghworld::{answer, node, world_for};
use common::World;
use serde_json::{json, Value};

const HEAD: &str = "abc1234def5678";
const T2: &str = "2026-11-02T10:02:00Z";

/// GitHub's world: PR 167 of yours at a head that is a commit id, with a finding of yours open.
fn github(w: &World) {
    let fields = json!({"headRefOid": HEAD, "reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it")]}});
    let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

fn hand(w: &World, what: &str) {
    let run = at(w, B, &["change", "orders", "167", what]);
    assert_eq!(run.code, 0, "{}", run.err);
}

/// The `closed` words of a handed change on the card; null while it is open.
fn closed(card: &Value, id: &str) -> Value {
    card["handed"]
        .as_array()
        .and_then(|list| list.iter().find(|one| one["id"] == id))
        .unwrap_or_else(|| panic!("no {id} in {}", card["handed"]))["closed"]
        .clone()
}

#[test]
fn a_newer_change_replaces_an_older_move_and_the_head_that_is_the_move_settles_it() {
    let w = told_on(github);
    hand(&w, "move the branch onto 1111111");
    hand(&w, "move the branch onto 2222222");
    hand(&w, "rename it too");
    hand(&w, "move the branch onto abc1234");
    let card = my_card(&w, B);
    assert_eq!(closed(&card, "h1"), "replaced by h2", "{}", card["handed"]);
    assert_eq!(closed(&card, "h2"), "replaced by h3", "{}", card["handed"]);
    assert_eq!(
        closed(&card, "h3"),
        Value::Null,
        "a plain change is never replaced"
    );
    assert_eq!(
        closed(&card, "h4"),
        Value::Null,
        "the head is not there yet"
    );

    // the check reads the head: it is the commit h4 names
    at(&w, T2, &["check", "--once"]);
    let card = my_card(&w, T2);
    assert_eq!(closed(&card, "h4"), "done in abc1234", "{}", card["handed"]);
    assert_eq!(
        closed(&card, "h1"),
        "replaced by h2",
        "a closed one keeps its words"
    );
}
