use prw_pr::picture::{Picture, PrFlags, Review, Said, TeamAsk};
use prw_pr::pr::Pr;
use prw_types::CommitSha;

use super::Place;
use crate::card::Card;
use crate::onecard::card;
use crate::section::Section;
use crate::tag::Tag;

fn sha(ch: &str) -> CommitSha {
    ch.repeat(40).parse().unwrap()
}

fn asked(pic: Picture) -> Card {
    let mut asked = card(
        Pr::InReview,
        "",
        Picture {
            author: "ann".into(),
            head: Some(sha("a")),
            ..pic
        },
    );
    asked.author_name = "Ann Lee".into();
    asked
}

fn reviewed_at(head: &str) -> Vec<Review> {
    vec![Review {
        by: "me".into(),
        state: "COMMENTED".into(),
        head: Some(sha(head)),
        mine: true,
        by_a_person: true,
        url: String::new(),
        at: "2026-11-02T09:00:00Z".into(),
        lock: None,
    }]
}

fn you() -> PrFlags {
    PrFlags {
        review_requested: true,
        ..PrFlags::default()
    }
}

fn your_team() -> TeamAsk {
    TeamAsk {
        team_requested: true,
        ..TeamAsk::default()
    }
}

fn asked_again_words(card: &Card) -> String {
    let place = Place::new(card);
    assert_eq!(place.section(), Section::InReview);
    assert_eq!(place.tag(), Some(Tag::AskedAgain));
    assert!(!place.needs_you());
    place.detail()
}

#[test]
fn asked_again_with_nothing_new_says_so_for_you() {
    let card = asked(Picture {
        flags: you(),
        reviews: reviewed_at("a"),
        ..Picture::default()
    });
    assert_eq!(
        asked_again_words(&card),
        "Ann Lee asked you again · nothing new since your review"
    );
}

#[test]
fn asked_again_with_nothing_new_says_so_for_your_team() {
    let card = asked(Picture {
        team_ask: your_team(),
        reviews: reviewed_at("a"),
        ..Picture::default()
    });
    assert_eq!(
        asked_again_words(&card),
        "Ann Lee asked your team again · nothing new since your review"
    );
}

#[test]
fn asked_again_with_a_new_head_says_only_who_asked() {
    let card = asked(Picture {
        flags: you(),
        reviews: reviewed_at("b"),
        ..Picture::default()
    });
    assert_eq!(asked_again_words(&card), "Ann Lee asked you");
}

#[test]
fn asked_again_with_a_new_comment_says_only_who_asked() {
    let card = asked(Picture {
        flags: you(),
        reviews: reviewed_at("a"),
        said: vec![Said {
            by: "ann".into(),
            at: "2026-11-02T09:30:00Z".into(),
            ..Said::default()
        }],
        ..Picture::default()
    });
    assert_eq!(asked_again_words(&card), "Ann Lee asked you");
}

#[test]
fn asked_for_the_first_time_says_only_who_asked() {
    let card = asked(Picture {
        flags: you(),
        ..Picture::default()
    });
    let place = Place::new(&card);
    assert_eq!(place.section(), Section::ReviewRequested);
    assert_eq!(place.detail(), "Ann Lee asked you");
}

#[test]
fn changes_asked_detail_says_changes_asked() {
    let mut reviews = reviewed_at("a");
    reviews[0].state = "CHANGES_REQUESTED".into();
    let pr = asked(Picture {
        reviews,
        changes_url: "https://github.com/acme/api/pull/209#pullrequestreview-9".into(),
        ..Picture::default()
    });
    let place = Place::new(&pr);
    assert_eq!(place.tag(), Some(Tag::ChangesAsked));
    assert_eq!(place.detail(), "Changes asked");
}
