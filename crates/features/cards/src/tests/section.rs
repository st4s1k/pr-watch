use prw_pr::lockline::Lock;
use prw_pr::picture::{Picture, Review};
use prw_pr::pr::Pr;

use super::Section;
use crate::onecard::card;

fn review(mine: bool, state: &str, lock: Option<Lock>) -> Review {
    Review {
        by: String::new(),
        state: state.into(),
        head: None,
        mine,
        by_a_person: false,
        url: String::new(),
        at: String::new(),
        lock,
    }
}

#[test]
fn draft_row_wins_over_approval_pass_and_request() {
    let mut pic = Picture::default();
    pic.flags.draft = true;
    pic.flags.review_requested = true;
    pic.reviews.push(review(true, "APPROVED", None));
    let mut c = card(Pr::Held, "", pic);
    c.review.has_runs = true;
    assert_eq!(Section::of(&c), Section::Draft);
}

#[test]
fn approved_row_wins_over_held_and_in_review() {
    let mut pic = Picture::default();
    pic.flags.review_requested = true;
    pic.reviews.push(review(true, "APPROVED", None));
    let mut c = card(Pr::Held, "", pic);
    c.review.has_runs = true;
    assert_eq!(Section::of(&c), Section::Approved);
}

#[test]
fn moved_to_not_reviewed_by_hand_beats_in_review_and_request() {
    let mut pic = Picture::default();
    pic.flags.review_requested = true;
    let mut c = card(Pr::Held, "", pic);
    c.review.has_runs = true;
    assert_eq!(Section::of(&c), Section::NotReviewed);
}

#[test]
fn in_review_beats_review_requested() {
    let mut pic = Picture::default();
    pic.flags.review_requested = true;
    let mut c = card(Pr::InReview, "", pic);
    c.review.reviewed_at = "2026-12-08T00:00:00Z".into();
    assert_eq!(Section::of(&c), Section::InReview);
}

#[test]
fn review_requested_matches_user_or_team_ask() {
    let mut user_pic = Picture::default();
    user_pic.flags.review_requested = true;
    assert_eq!(
        Section::of(&card(Pr::InReview, "", user_pic)),
        Section::ReviewRequested
    );

    let mut team_pic = Picture::default();
    team_pic.team_ask.team_requested = true;
    assert_eq!(
        Section::of(&card(Pr::InReview, "", team_pic)),
        Section::ReviewRequested
    );
}

#[test]
fn fallback_without_ask_or_pass_is_not_reviewed() {
    assert_eq!(
        Section::of(&card(Pr::InReview, "", Picture::default())),
        Section::NotReviewed
    );
}

#[test]
fn a_dismissed_lock_alone_is_not_in_review() {
    let mut pic = Picture::default();
    pic.reviews.push(review(
        true,
        "DISMISSED",
        Some(Lock {
            step: 2,
            of: 6,
            name: "Code".into(),
            ..Lock::default()
        }),
    ));
    assert_eq!(
        Section::of(&card(Pr::InReview, "", pic)),
        Section::NotReviewed
    );
}

#[test]
fn an_approval_a_dismissed_lock_took_away_is_not_approved() {
    let mut pic = Picture::default();
    pic.reviews.push(review(true, "APPROVED", None));
    pic.reviews.push(review(
        true,
        "DISMISSED",
        prw_pr::lockline::of("**Reviewed** aaaaaaa · 2 comments · finished 11:00 UTC"),
    ));
    assert_eq!(Section::of(&card(Pr::InReview, "", pic)), Section::InReview);
}
