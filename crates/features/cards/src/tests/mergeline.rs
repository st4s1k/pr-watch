use prw_pr::picture::{Picture, Review};

use super::*;
use crate::onecard::card;

fn ready() -> Picture {
    let review = |by: &str, state: &str, mine: bool| Review {
        by: by.into(),
        state: state.into(),
        head: "a000167".parse().ok(),
        mine,
        by_a_person: !mine,
        url: String::new(),
        at: String::new(),
        lock: None,
    };
    let mut pic = Picture {
        mine: true,
        head: "a000167".parse().ok(),
        base: "main".into(),
        main: "main".into(),
        reviews: vec![
            review("me", "COMMENTED", true),
            review("ann", "APPROVED", false),
        ],
        ..Picture::default()
    };
    pic.merge_facts.review_decision = "APPROVED".into();
    pic
}

fn shown(pic: &Picture) -> Value {
    let mut card = card(Pr::WaitsForApproval, "", pic.clone());
    card.merge.auto = true;
    MergeLine::new(&card).json(true, "")
}

#[test]
fn a_pr_that_misses_nothing_merges_and_its_card_says_so() {
    let pic = ready();
    assert!(pic.ready_to_merge());
    let line = shown(&pic);
    assert_eq!(line["kind"], "ready");
    assert_eq!(line["text"], "merges when approved and green");
}

#[test]
fn a_pr_that_misses_a_row_does_not_merge_and_its_card_says_the_words_of_the_row() {
    type Change = fn(&mut Picture);
    let until = format!("waits for checks until {}", clock::local_time(0));
    let cases: [(Change, &str); 21] = [
        (|p| p.main.clear(), "waits for the next check"),
        (
            |p| p.base = "release/1.0".into(),
            "not merged: its base is release/1.0",
        ),
        (
            |p| p.held = Some("held: waits for Lena".into()),
            "held: waits for Lena",
        ),
        (|p| p.flags.draft = true, "waits: it is a draft"),
        (|p| p.pass.active = true, "waits for its private review"),
        (
            |p| p.staged.fixes = true,
            "waits for your push of the fixes",
        ),
        (|p| p.findings = 2, "waits for 2 open findings"),
        (|p| p.teammate_comments = 1, "waits for 1 open comment"),
        (
            |p| p.talk.change_asked = true,
            "waits for a change you asked for",
        ),
        (
            |p| p.waits = vec!["changes requested".into()],
            "waits: changes requested",
        ),
        (
            |p| p.merge_facts.review_decision = "REVIEW_REQUIRED".into(),
            "waits for an approval",
        ),
        (
            |p| p.reviews[1].head = "a000166".parse().ok(),
            "waits for an approval of the new commit",
        ),
        (
            |p| p.main_diff.conflicts = true,
            "waits: it conflicts with main",
        ),
        (|p| p.main_diff.behind_main = true, "waits: behind main"),
        (|p| p.checks.failing = 1, "waits: a check failed"),
        (|p| p.checks.pending = 1, "waits for checks"),
        (|p| p.first_check_until = Some(0), &until),
        (
            |p| p.merge_facts.not_compared = true,
            "waits for a compare with main",
        ),
        (
            |p| p.flags.unsure = true,
            "waits for GitHub to check it merges",
        ),
        (
            |p| p.merge_state = "BLOCKED".into(),
            "GitHub blocks the merge: a rule of the repo PR Watch cannot read",
        ),
        (
            |p| {
                p.merge_state = "BLOCKED".into();
                p.missing_checks = vec!["build".into()];
            },
            "GitHub blocks the merge: build never ran on this PR",
        ),
    ];
    for (change, words) in cases {
        let mut pic = ready();
        change(&mut pic);
        assert!(!pic.ready_to_merge(), "merges, but the card says {words}");
        assert_eq!(shown(&pic)["text"], words);
    }
}
