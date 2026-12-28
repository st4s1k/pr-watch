use prw_answers::mineparts::AutoReviewLine;
use prw_answers::reviewnote::{QueuedNote, UsageWaitNote};
use prw_answers::reviews::{CardTone, Held, Said};
use prw_types::{clock, PrNumber};
use serde_json::Value;

use super::ReviewGo;
use crate::pageheader::PageHeader;
use crate::reviewcard::Runs;
use crate::section::Section;
use crate::tag::Tag;
use crate::teammate::{RepoState, TeammateCard};

const IDLE: Runs = Runs {
    live: false,
    shown: false,
};
const RUNNING: Runs = Runs {
    live: true,
    shown: true,
};

#[derive(Clone)]
struct World {
    header: PageHeader,
    repos: Vec<RepoState>,
}

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn answer() -> World {
    let mut header = PageHeader::calm();
    header.auto_review.hours.from = "09:00".into();
    World {
        header,
        repos: Vec::new(),
    }
}

fn pr() -> TeammateCard {
    TeammateCard {
        head: "abc1234def5678".into(),
        level: "full".into(),
        can_move: false,
        ..TeammateCard::calm()
    }
}

fn go_of<'a>(pr: &'a TeammateCard, world: &'a World, runs: Runs) -> ReviewGo<'a> {
    ReviewGo::new(pr, &world.header, &world.repos, runs, now())
}

fn go(pr: &TeammateCard) -> Value {
    serde_json::to_value(go_of(pr, &answer(), IDLE).go()).unwrap()
}

fn go_val(pr: &TeammateCard, world: &World, runs: Runs) -> Value {
    serde_json::to_value(go_of(pr, world, runs).go()).unwrap()
}

fn queued_val(pr: &TeammateCard, world: &World, runs: Runs) -> Value {
    serde_json::to_value(go_of(pr, world, runs).queued()).unwrap()
}

fn quiet_val(pr: &TeammateCard, world: &World, runs: Runs) -> Value {
    serde_json::to_value(go_of(pr, world, runs).quiet()).unwrap()
}

fn in_line(place: i64) -> TeammateCard {
    let mut one = pr();
    one.note.queued = Some(QueuedNote {
        why: "auto".into(),
        place: Some(place),
        ..QueuedNote::default()
    });
    one
}

fn asked(place: i64) -> TeammateCard {
    let mut one = in_line(place);
    one.note.queued.as_mut().unwrap().flags.asked = true;
    one
}

#[test]
fn review_now_asks_only_while_the_pr_switch_is_off() {
    for (on, asks) in [(false, true), (true, false)] {
        let mut one = pr();
        one.auto_review = Some(AutoReviewLine {
            on,
            words: String::new(),
        });
        assert_eq!(go(&one)["asks"], asks, "switch on: {on}");
    }
}

fn words(shown: &Value) -> &str {
    shown["words"].as_str().unwrap_or("")
}

fn with_workers(most: u32, busy: &[&str]) -> World {
    let mut status = answer();
    status.header.background.at_once.prs = most;
    status.header.background.runs.prs = busy.iter().map(|key| (*key).to_string()).collect();
    status
}

#[test]
fn review_now_stands_while_no_review_runs_or_waits() {
    let shown = go(&pr());
    assert_eq!(
        (words(&shown), shown["do"].as_str()),
        ("Review now", Some("review-now"))
    );
    assert_eq!(shown["askFor"], "full");
    assert_eq!(shown["off"], false);
    assert!(
        shown["tip"]
            .as_str()
            .unwrap()
            .starts_with("A full review of this PR in the background now"),
        "its tip says what it does"
    );

    let mut waiting = pr();
    waiting.note.queued = Some(QueuedNote {
        quiet_until: Some("2026-11-23T13:00:00Z".into()),
        why: "auto".into(),
        ..QueuedNote::default()
    });
    assert_eq!(
        words(&go(&waiting)),
        "Review now",
        "a PR that waits for its author has no wait to skip: Review now"
    );

    let mut hours = pr();
    hours.note.queued = Some(QueuedNote {
        why: "hours".into(),
        place: Some(1),
        ..QueuedNote::default()
    });
    assert_eq!(
        words(&go(&hours)),
        "Review now",
        "a PR that waits for the review hours starts now"
    );

    let mut comments = pr();
    comments.level = "comments".into();
    comments.level_why = "a rule leaves it out".into();
    let tip = go(&comments)["tip"].as_str().unwrap().to_string();
    assert!(
        tip.contains(
            "Comments only (a rule leaves it out): the review holds the merge while it runs"
        ),
        "{tip}"
    );

    let mut none = pr();
    none.level = "none".into();
    assert_eq!(
        go(&none)["tip"],
        "Comments only: no approval, no change request",
        "a level of none says it leaves only comments"
    );
}

#[test]
fn none_while_a_review_runs_a_claim_holds_it_or_background_is_off() {
    assert!(
        go_of(&pr(), &answer(), RUNNING).go().is_none(),
        "a review runs"
    );

    let mut off = answer();
    off.header.background.active = false;
    off.header.background.asks = false;
    assert!(
        go_of(&pr(), &off, IDLE).go().is_none(),
        "no background review starts by itself"
    );

    off.header.background.asks = true;
    assert_eq!(
        words(&go_val(&pr(), &off, IDLE)),
        "Review now",
        "a background that asks first still takes the press"
    );
}

#[test]
fn a_press_in_line_says_queued_and_is_off() {
    let one = asked(1);
    let shown = go(&one);
    assert_eq!(
        (words(&shown), shown["off"].as_bool()),
        ("Queued", Some(true))
    );
    assert_eq!(
        shown["tip"],
        "Queued for a background review: Open blockers below says when it starts"
    );
    assert!(go_of(&one, &answer(), IDLE).asked());

    let mut retry = asked(1);
    retry.note.queued.as_mut().unwrap().wait.retried = true;
    assert!(
        go_of(&retry, &answer(), IDLE).asked(),
        "a retry you sent ahead is queued too"
    );

    let mut placed = asked(1);
    placed.note.queued.as_mut().unwrap().flags.placed = true;
    assert!(
        !go_of(&placed, &answer(), IDLE).asked(),
        "a PR you placed since stands in your order"
    );

    assert!(
        !go_of(&one, &answer(), RUNNING).asked(),
        "a review that runs says its own steps"
    );
}

#[test]
fn go_first_only_while_no_free_worker_takes_it() {
    let busy = with_workers(1, &["web#7"]);
    let shown = go_val(&in_line(1), &busy, IDLE);
    assert_eq!(
        (words(&shown), shown["off"].as_bool()),
        ("Go first", Some(false))
    );
    assert_eq!(shown["do"], "review-now");
    assert_eq!(shown["askFor"], "first");

    let free = with_workers(2, &["web#7"]);
    assert!(
        go_of(&in_line(1), &free, IDLE).go().is_none(),
        "a free worker takes it at once"
    );
    assert_eq!(
        words(&go_val(&in_line(2), &free, IDLE)),
        "Go first",
        "the second waits for the first"
    );

    let mut manual = free.clone();
    manual.header.watcher.manual = true;
    assert_eq!(
        words(&go_val(&in_line(1), &manual, IDLE)),
        "Go first",
        "in Manual nothing starts by itself"
    );

    let mut hours_off = busy.clone();
    hours_off.header.auto_review.hours.active = false;
    assert_eq!(
        words(&go_val(&in_line(1), &hours_off, IDLE)),
        "Review now",
        "with the hours off it is not in line for a pass"
    );
}

#[test]
fn a_waiting_look_leaves_the_card_its_review_now() {
    let busy = with_workers(1, &["web#7"]);
    let mut hours_off = answer();
    hours_off.header.auto_review.hours.active = false;
    for look in ["checks", "conflict"] {
        let mut one = in_line(1);
        let q = one.note.queued.as_mut().unwrap();
        if look == "checks" {
            q.short.checks = true;
        } else {
            q.short.conflict = true;
        }
        for status in [&answer(), &busy, &hours_off] {
            let shown = go_val(&one, status, IDLE);
            assert_eq!(words(&shown), "Review now", "{look}");
            assert_eq!(shown["do"], "review-now", "{look}");
        }
    }
}

#[test]
fn the_queued_line_names_the_pr_before_it_and_the_workers() {
    let mut status = with_workers(2, &["web#7", "web#8"]);
    let mut first = pr();
    first.number = PrNumber::new(90);
    first.note.queued = Some(QueuedNote {
        place: Some(1),
        ..QueuedNote::default()
    });
    let mut second = pr();
    second.number = PrNumber::new(91);
    second.note.queued = Some(QueuedNote {
        place: Some(2),
        wait: prw_answers::reviewnote::QueuedWaitFlags {
            private: true,
            ..prw_answers::reviewnote::QueuedWaitFlags::default()
        },
        ..QueuedNote::default()
    });
    status.repos = vec![RepoState {
        name: "api".into(),
        prs: vec![first, second],
        ..RepoState::default()
    }];
    let queued = queued_val(&asked(2), &status, IDLE);
    assert_eq!(
        queued["words"],
        "Review queued · 2nd · starts after api #90 · 2 workers, both busy"
    );
    assert_eq!(queued["spin"], false);

    let status = with_workers(1, &["web#7"]);
    assert_eq!(
        queued_val(&asked(1), &status, IDLE)["words"],
        "Review queued · starts after web #7",
        "first in line: it starts after the pass that runs"
    );

    let mut manual = status.clone();
    manual.header.watcher.manual = true;
    assert_eq!(
        queued_val(&asked(1), &manual, IDLE)["words"],
        "Review queued · starts at the first Check now after web #7"
    );

    assert_eq!(
        queued_val(&asked(3), &status, IDLE)["words"],
        "Review queued · 3rd · starts after the one before it",
        "no PR of the queue is third: the one before it"
    );
}

#[test]
fn the_queued_line_says_a_limit_and_a_held_start() {
    let status = answer();
    let reset = clock::stamp(now() + 3600);
    let at = clock::when(clock::parse(&reset).unwrap(), now());

    let mut plan = asked(1);
    plan.note.queued.as_mut().unwrap().plan_until = Some(reset.clone());
    assert_eq!(
        queued_val(&plan, &status, IDLE)["words"],
        format!("Review queued · waits: your plan's limit · goes on about {at}")
    );

    let mut usage = asked(1);
    usage.note.queued.as_mut().unwrap().usage_wait = Some(UsageWaitNote {
        limit: Some("week budget".into()),
        until: Some(reset),
        prompt: "run it for me".into(),
    });
    let queued = go_of(&usage, &status, IDLE).queued().unwrap();
    assert_eq!(
        queued.words,
        format!("Review queued · Waiting for gate · until {at}")
    );
    assert_eq!(
        queued.held,
        Some(Held {
            prompt: "run it for me".into(),
            key: "api#212".into(),
            copy: Said {
                words: "Copy as prompt".into(),
                tone: CardTone::Muted,
                tip: "The line that starts this review in a session of yours, to paste there"
                    .into(),
            },
            mine: Said {
                words: "Open in my session".into(),
                tone: CardTone::Muted,
                tip: "Your own session on this PR, in your folder of api, started with that line"
                    .into(),
            },
        }),
        "a limit's start can be carried on in a session of yours, with the words of both"
    );
    assert!(go_of(&plan, &status, IDLE).queued().unwrap().held.is_none());
}

#[test]
fn with_nothing_to_say_it_is_starting() {
    let queued = queued_val(&asked(1), &answer(), IDLE);
    assert_eq!(queued["words"], "Review starting…");
    assert_eq!(
        queued["spin"], true,
        "a free worker takes it: it only turns"
    );
    assert!(queued["held"].is_null());

    assert!(
        go_of(&pr(), &answer(), IDLE).queued().is_none(),
        "no line while nothing was asked"
    );
}

#[test]
fn move_to_not_reviewed_only_shows_when_can_move_is_true() {
    let mut one = pr();
    assert!(go_of(&one, &answer(), IDLE).quiet().is_none());

    one.can_move = true;
    let shown = quiet_val(&one, &answer(), IDLE);
    assert_eq!(
        (words(&shown), shown["do"].as_str()),
        ("Move to Not reviewed", Some("quiet-move"))
    );
    assert!(shown["tip"]
        .as_str()
        .unwrap()
        .starts_with("Move this PR to Not reviewed"));
}

#[test]
fn the_stamp_joins_what_a_refusal_depends_on() {
    let mut one = in_line(1);
    one.section = Section::InReview;
    one.tag = Some(Tag::Queued);
    assert_eq!(
        go_of(&one, &answer(), IDLE).stamp(),
        "in_review Queued abc1234def5678 Lena asked for a look true"
    );
    one.note.queued = None;
    one.head = "fff0000".into();
    assert_eq!(
        go_of(&one, &answer(), IDLE).stamp(),
        "in_review Queued fff0000 Lena asked for a look false",
        "a push, a pass or a new limit changes it"
    );
}
