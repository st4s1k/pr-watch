//! A pass of your own PR that ends after a stale picture sent the PR to Behind main leaves it nowhere to stay, end to
//! end: `prw` run as a program with the fake gh. The pass ended "nothing" at head H, GitHub still said behind main,
//! the rebase is done "rebased" and the head is still H, which was reviewed: the PR does not go back to In review, and
//! when it did (a pass queued meanwhile) the next check finds the head reviewed, no pass queued and no pass running,
//! so the PR leaves In review (never parks there).
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::{BRANCH, TITLE};
use common::{tag_env, World};
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
const REVIEW: &str = "ORD-5-orders-167-review";
const NOW: &str = "2026-11-02T10:00:00Z";

/// GitHub's world: your PR 167 at head h1, and GitHub still says it is behind main.
fn github(w: &World) {
    let fields = json!({"headRefOid": "h1", "headRefName": BRANCH, "baseRefName": "main",
        "mergeable": "MERGEABLE", "mergeStateStatus": "BEHIND"});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
}

fn prw(w: &World, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = NOW.into();
    let (args, log) = (w.log("stale-args"), w.log("stale"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    let run = w.run(&env, "", words);
    assert_eq!(run.code, 0, "{}", run.err);
    run
}

fn row(w: &World) -> Value {
    let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
    let rows = list["states"].as_array().unwrap();
    rows.iter()
        .find(|k| k["key"] == "orders#167")
        .cloned()
        .expect("orders#167 kept")
}

fn job(w: &World) -> String {
    row(w)["job"].as_str().expect("a job").to_string()
}

fn passes(w: &World, state: &str) -> i64 {
    let sql = format!("SELECT COUNT(*) FROM states WHERE tbl = 'pass' AND key = 'orders#167' AND state = '{state}'");
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.query_row(&sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn a_pr_of_yours_left_in_review_by_a_stale_picture_leaves_it_at_the_next_check() {
    let w = World::new(CONFIG);
    github(&w);
    prw(&w, &["check", "--once"]);
    assert_eq!(row(&w)["state"], "behind_main");

    // the rebase is done, the head is the same; the kept picture still says behind main
    let rebase = job(&w);
    prw(
        &w,
        &["state", "done", "orders#167", "rebased", "--job", &rebase],
    );
    assert_eq!(row(&w)["state"], "in_review");

    // a pass of the head, ended with nothing
    prw(&w, &["review-mine", "orders", "167"]);
    let start = w.run(
        &[("PR_WATCH_BACKGROUND", REVIEW)],
        "",
        &["review", "self-start", "orders", "167"],
    );
    assert_eq!(start.code, 0, "{}", start.err);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    let text = json!({"head": "h1", "summary": "done", "findings": [], "fixed": []});
    std::fs::write(&file, text.to_string()).unwrap();
    let end = w.run(
        &[("PR_WATCH_BACKGROUND", REVIEW)],
        "",
        &["review", "self-end", "orders", "167", "--file", &file],
    );
    assert_eq!(end.code, 0, "{}", end.err);
    assert_eq!(row(&w)["state"], "behind_main", "the stale picture wins");

    // the second rebase changes nothing
    let again = job(&w);
    prw(
        &w,
        &["state", "done", "orders#167", "rebased", "--job", &again],
    );
    // the head is the one the pass read: a rebase that moved nothing sends the PR nowhere to wait for a pass
    assert_ne!(row(&w)["state"], "behind_main");

    prw(&w, &["check", "--once"]);
    let after = row(&w);
    assert_ne!(after["state"], "in_review", "{after}");
    assert_eq!(after["parked"], false, "{after}");
    assert_eq!(passes(&w, "queued") + passes(&w, "running"), 0);
}
