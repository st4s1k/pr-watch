//! A pass that hangs ends by itself, end to end: `prw` run as a program with the fake gh and the fake claude. A pass
//! whose session went idle, or that ran past `auto_review.session_minutes`, ends and frees its worker. The first stop at
//! the time limit tries the pass once more; a second one, or a Stop you press, does not.
use crate::common;

use common::reviewsworld::{check, github, prw, CONFIG, T1};
use common::World;
use serde_json::Value;

use crate::common::reviewsworld::{card, running, serve, status};

const ID: &str = "orders-201-review";
const MIN_31: &str = "2026-11-02T10:31:00Z";
const MIN_62: &str = "2026-11-02T11:02:00Z";
const MIN_5: &str = "2026-11-02T10:05:00Z";

fn pass_state(w: &World) -> String {
    let list: Value = w.s.prw(&["state", "list", "pass", "--json"]).json();
    list["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["key"] == "orders#201")
        .map_or("none".into(), |k| k["state"].as_str().unwrap().into())
}

fn config() -> String {
    CONFIG.replace("\"max_per_day\": 2", "\"max_per_day\": null")
}

#[test]
fn a_pass_whose_session_went_idle_ends_and_frees_its_worker() {
    // on Sonnet: an idle Opus review is told to go on first (reviews_goon.rs)
    let sonnet = config().replace(
        "\"auto_review\": {",
        "\"auto_review\": {\"models\": {\"full\": {\"model\": \"sonnet\"}},",
    );
    let w = World::new(&sonnet);
    github(&w);
    check(&w, T1);
    assert_eq!(running(&w), [ID]);
    assert_eq!(pass_state(&w), "running");
    let idle = w.s.prw(&["event", ID, "idle"]);
    assert_eq!(idle.code, 0, "{}", idle.err);
    check(&w, MIN_5);
    assert_eq!(pass_state(&w), "ended");
    // the next PR in line has the worker
    assert_eq!(running(&w), ["orders-202-review"]);
}

#[test]
fn a_pass_past_its_time_limit_ends_even_with_no_events_and_is_tried_once_more() {
    let w = World::new(&config());
    github(&w);
    check(&w, T1);
    assert_eq!(pass_state(&w), "running");
    check(&w, MIN_31);
    // the first stop at the limit: tried once more, but last in line; 202 has the worker
    assert_eq!(pass_state(&w), "queued", "tried once more");
    let server = serve(&w, MIN_31);
    let queued = card(&status(&server), 201)["queued"].clone();
    server.stop();
    assert_eq!(queued["retried"], true, "{queued}");
    assert_eq!(running(&w), ["orders-202-review"]);
    // 202 and 204 are done with: the retry gets its turn
    for number in ["202", "204"] {
        let stop = prw(&w, MIN_31, &["review-stop", "orders", number]);
        assert_eq!(stop.code, 0, "{}", stop.err);
    }
    check(&w, MIN_31);
    assert_eq!(pass_state(&w), "running", "the retry runs");
    // the second stop at the limit: ended, no third try
    check(&w, MIN_62);
    assert_eq!(pass_state(&w), "ended");
    check(&w, "2026-11-02T11:10:00Z");
    assert_eq!(pass_state(&w), "ended", "no automatic third try");
}

#[test]
fn a_stop_you_press_is_no_try() {
    let w = World::new(&config());
    github(&w);
    check(&w, T1);
    let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
    assert_eq!(stop.code, 0, "{}", stop.err);
    check(&w, MIN_31);
    assert_eq!(pass_state(&w), "ended");
}

#[test]
fn a_stop_ends_a_pass_whose_pr_was_merged_meanwhile() {
    let w = World::new(&config());
    github(&w);
    check(&w, T1);
    w.s.world(
        &serde_json::json!({"answers": [
            common::ghworld::answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "202\n".into()),
        ]})
        .to_string(),
    );
    check(&w, MIN_5);
    let stop = prw(&w, MIN_5, &["review-stop", "orders", "201"]);
    assert!(!stop.out.contains("not an open PR"), "{}", stop.out);
    assert_eq!(pass_state(&w), "ended");
}
