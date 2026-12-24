use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;

use super::*;
use crate::onecard::card;

#[test]
fn a_thread_keeps_the_kind_it_has_on_github() {
    let thread = |id: &str, kind: &str| Thread {
        id: id.into(),
        by: "Omar".into(),
        kind: kind.into(),
        ..Thread::default()
    };
    let pic = Picture {
        threads: vec![
            thread("t1", ""),
            thread("t2", "conversation"),
            thread("t3", "review"),
        ],
        ..Picture::default()
    };
    let team = Team::new(&card(Pr::InReview, "", pic)).json();
    let kinds: Vec<&Value> = team["threads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["kind"])
        .collect();
    assert_eq!(kinds, ["", "conversation", "review"]);
}

#[test]
fn a_teammates_review_lock_does_not_count_as_changes_requested() {
    use prw_pr::lockline::Heading;

    let review = |by: &str, body: &str| prw_pr::picture::Review {
        by: by.into(),
        state: "CHANGES_REQUESTED".into(),
        lock: prw_pr::lockline::of(body),
        ..prw_pr::picture::Review::default()
    };
    let pic = Picture {
        reviews: vec![
            review("bo", &format!("{} · step 3 of 6", Heading::running())),
            review("cy", &Heading::stopped(3)),
            review("ann", "Please rename it."),
        ],
        ..Picture::default()
    };
    let team = Team::new(&card(Pr::InReview, "", pic)).build();
    assert_eq!(team.changes_requested, ["ann"]);
}
