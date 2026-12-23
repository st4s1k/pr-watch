use prw_answers::mineparts::AutoReviewLine;
use prw_answers::reviewnote::{BackgroundNote, QueuedNote};
use prw_types::{clock, AskFor, PrNumber};

use super::MineGo;
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn header() -> PageHeader {
    let mut header = PageHeader::calm();
    header.auto_review.hours.from = "09:00".into();
    header
}

fn pr() -> OwnCard {
    OwnCard {
        repo: "api".into(),
        number: PrNumber::new(221),
        ..OwnCard::default()
    }
}

fn go_of(pr: &OwnCard, header: &PageHeader, now: i64) -> Option<prw_answers::myprs::Go> {
    MineGo::of(pr, header, now)
}

fn words(pr: &OwnCard, header: &PageHeader) -> Option<String> {
    go_of(pr, header, now()).map(|go| go.words)
}

#[test]
fn a_card_nothing_waits_on_offers_review_now() {
    let press = go_of(&pr(), &header(), now()).unwrap();
    assert_eq!(press.word, "review-mine");
    assert_eq!(press.words, "Review now");
    assert!(!press.off);
    assert_eq!(press.ask_for, AskFor::Full);
}

#[test]
fn review_now_asks_only_while_the_pr_switch_is_off() {
    for (on, asks) in [(false, true), (true, false)] {
        let mut one = pr();
        one.auto_review = Some(AutoReviewLine {
            on,
            words: String::new(),
        });
        let press = go_of(&one, &header(), now()).unwrap();
        assert_eq!(press.asks, asks, "switch on: {on}");
    }
}

#[test]
fn a_review_that_runs_offers_nothing_here() {
    let mut running = pr();
    running.note.background = Some(BackgroundNote {
        phase: "reviewing".into(),
        ..BackgroundNote::default()
    });
    assert!(go_of(&running, &header(), now()).is_none());
}

#[test]
fn a_card_the_check_starts_by_itself_offers_nothing() {
    let mut by_itself = pr();
    by_itself.starts_by_itself = true;
    assert!(go_of(&by_itself, &header(), now()).is_none());
}

#[test]
fn in_line_behind_a_worker_it_offers_go_first() {
    let mut waiting = pr();
    waiting.note.queued = Some(QueuedNote {
        why: "auto".into(),
        place: Some(2),
        ..QueuedNote::default()
    });
    let press = go_of(&waiting, &header(), now()).unwrap();
    assert_eq!(press.words, "Go first");
    assert_eq!(press.ask_for, AskFor::First);
}

#[test]
fn in_line_outside_the_hours_it_offers_review_now_which_asks_for_the_full_review() {
    let mut waiting = pr();
    waiting.note.queued = Some(QueuedNote {
        why: "auto".into(),
        place: Some(2),
        ..QueuedNote::default()
    });
    let mut outside = header();
    outside.auto_review.hours.active = false;
    let press = go_of(&waiting, &outside, now()).unwrap();
    assert_eq!(press.words, "Review now");
    assert_eq!(press.ask_for, AskFor::Full);
}

#[test]
fn in_line_with_a_free_worker_it_offers_nothing() {
    let mut next = pr();
    next.note.queued = Some(QueuedNote {
        why: "auto".into(),
        place: Some(1),
        ..QueuedNote::default()
    });
    assert!(go_of(&next, &header(), now()).is_none());
}

#[test]
fn sent_ahead_it_offers_nothing_more() {
    let mut sent = pr();
    sent.note.queued = Some(QueuedNote {
        why: "auto".into(),
        place: Some(2),
        flags: prw_answers::reviewnote::QueuedFlags {
            asked: true,
            ..prw_answers::reviewnote::QueuedFlags::default()
        },
        ..QueuedNote::default()
    });
    assert!(go_of(&sent, &header(), now()).is_none());
}

#[test]
fn with_the_background_off_review_now_is_cut_off_and_says_why() {
    let mut off = header();
    off.background.active = false;
    off.background.asks = false;
    off.background.why = Some("the usage limit is reached".into());
    let press = go_of(&pr(), &off, now()).unwrap();
    assert_eq!(press.words, "Review now");
    assert!(press.off);
    assert_eq!(
        press.tip,
        "Private reviews run in the background: the usage limit is reached"
    );
}

fn nothing_starts() -> PageHeader {
    let mut off = header();
    off.background.active = false;
    off.background.asks = true;
    off
}

#[test]
fn with_automatic_review_off_a_review_in_line_offers_go_first_when_its_pr_starts_it() {
    for (on, asked, offered) in [
        (true, false, Some("Go first".to_string())),
        (false, true, Some("Go first".to_string())),
        (false, false, None),
    ] {
        let mut waiting = pr();
        waiting.auto_review = Some(AutoReviewLine {
            on,
            words: String::new(),
        });
        waiting.note.queued = Some(QueuedNote {
            why: "auto".into(),
            place: Some(2),
            flags: prw_answers::reviewnote::QueuedFlags {
                asked,
                placed: asked,
                ..prw_answers::reviewnote::QueuedFlags::default()
            },
            ..QueuedNote::default()
        });
        assert_eq!(
            words(&waiting, &nothing_starts()),
            offered,
            "switch on: {on}, asked: {asked}"
        );
    }
}
