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
