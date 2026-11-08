//! A queued pass that nothing holds and whose session cannot start (here: `pr-watch-session` is not next to `prw`)
//! makes one record in Errors once it has been queued 10 minutes, not at each check. `prw` runs as a program with the
//! fake gh.
use crate::common::reviewsworld::{check, github, CONFIG, T1, T1_5};
use crate::common::World;
use serde_json::Value;

const T1_9: &str = "2026-11-02T10:09:00Z";
const T1_11: &str = "2026-11-02T10:11:00Z";
const T1_13: &str = "2026-11-02T10:13:00Z";

fn records(w: &World) -> Vec<Value> {
    let errors = w.s.prw(&["errors", "--json"]).json();
    errors["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["source"] == "review-start:orders#201")
        .cloned()
        .collect()
}

#[test]
fn a_pass_whose_session_cannot_start_makes_one_record_after_ten_minutes() {
    let w = World::alone(CONFIG);
    github(&w);
    check(&w, T1);
    check(&w, T1_5);
    check(&w, T1_9);
    assert!(records(&w).is_empty(), "{:?}", records(&w));
    check(&w, T1_11);
    let found = records(&w);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]["detail"]
            .to_string()
            .contains("is not next to prw"),
        "{found:?}"
    );
    check(&w, T1_13);
    let again = records(&w);
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!(again[0]["count"], 1, "{again:?}");
}
