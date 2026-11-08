//! With `auto_review.background` off no review session starts by itself, as the old app did, end to end: `prw` runs as a
//! program with the fake gh and the fake claude. The check queues the passes and starts none; a press on Review now
//! still starts one.
use crate::common;

use common::reviewsworld::{check, github, prw, CONFIG, T1};
use common::World;

#[test]
fn background_off_queues_the_passes_and_starts_none_but_review_now_still_starts_one() {
    let w = World::new(&CONFIG.replace(
        "\"auto_review\": {\"on\": true",
        "\"auto_review\": {\"on\": true, \"background\": false",
    ));
    github(&w);
    check(&w, T1);
    check(&w, T1);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
    assert!(
        list["states"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["state"] == "in_review"),
        "the passes wait queued: {list}"
    );

    let asked = prw(&w, T1, &["review-now", "orders", "201"]);
    assert_eq!(asked.code, 0, "{}", asked.err);
    check(&w, T1);
    let live: Vec<_> = w
        .sessions()
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(live, ["orders-201-review"], "only the asked pass starts");
}
