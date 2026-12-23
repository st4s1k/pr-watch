use prw_types::{clock, AskFor};
use serde_json::{json, Value};

use super::MineGo;

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn answer() -> Value {
    json!({
        "background": {"active": true, "atOnce": {"mine": 1}, "runs": {"mine": []}},
        "autoReview": {"hours": {"from": "09:00", "active": true}},
        "watcher": {"interval": 60, "off": false},
        "repos": [],
    })
}

fn pr() -> Value {
    json!({"repo": "api", "number": 221, "queued": null, "background": null, "startsByItself": false})
}

fn words(pr: &Value, answer: &Value) -> Option<String> {
    MineGo::of(pr, answer, now()).map(|go| go.words)
}

#[test]
fn a_card_nothing_waits_on_offers_review_now() {
    let press = MineGo::of(&pr(), &answer(), now()).unwrap();
    assert_eq!(press.word, "review-mine");
    assert_eq!(press.words, "Review now");
    assert!(!press.off);
    assert_eq!(press.ask_for, AskFor::Full);
}

#[test]
fn review_now_asks_only_while_the_pr_switch_is_off() {
    for (on, asks) in [(false, true), (true, false)] {
        let mut one = pr();
        one["autoReview"] = json!({"on": on});
        let press = MineGo::of(&one, &answer(), now()).unwrap();
        assert_eq!(press.asks, asks, "switch on: {on}");
    }
}

#[test]
fn a_review_that_runs_offers_nothing_here() {
    let mut running = pr();
    running["background"] = json!({"phase": "reviewing"});
    assert!(MineGo::of(&running, &answer(), now()).is_none());
}

#[test]
fn a_card_the_check_starts_by_itself_offers_nothing() {
    let mut by_itself = pr();
    by_itself["startsByItself"] = json!(true);
    assert!(MineGo::of(&by_itself, &answer(), now()).is_none());
}

#[test]
fn in_line_behind_a_worker_it_offers_go_first() {
    let mut waiting = pr();
    waiting["queued"] = json!({"why": "auto", "place": 2});
    let press = MineGo::of(&waiting, &answer(), now()).unwrap();
    assert_eq!(press.words, "Go first");
    assert_eq!(press.ask_for, AskFor::First);
}

#[test]
fn in_line_outside_the_hours_it_offers_review_now_which_asks_for_the_full_review() {
    let mut waiting = pr();
    waiting["queued"] = json!({"why": "auto", "place": 2});
    let mut outside = answer();
    outside["autoReview"]["hours"]["active"] = json!(false);
    let press = MineGo::of(&waiting, &outside, now()).unwrap();
    assert_eq!(press.words, "Review now");
    assert_eq!(press.ask_for, AskFor::Full);
}

#[test]
fn in_line_with_a_free_worker_it_offers_nothing() {
    let mut next = pr();
    next["queued"] = json!({"why": "auto", "place": 1});
    assert!(MineGo::of(&next, &answer(), now()).is_none());
}

#[test]
fn sent_ahead_it_offers_nothing_more() {
    let mut sent = pr();
    sent["queued"] = json!({"why": "auto", "place": 2, "asked": true});
    assert!(MineGo::of(&sent, &answer(), now()).is_none());
}

#[test]
fn with_the_background_off_review_now_is_cut_off_and_says_why() {
    let mut off = answer();
    off["background"] = json!({"active": false, "why": "the usage limit is reached"});
    let press = MineGo::of(&pr(), &off, now()).unwrap();
    assert_eq!(press.words, "Review now");
    assert!(press.off);
    assert_eq!(
        press.tip,
        "Private reviews run in the background: the usage limit is reached"
    );
}

fn nothing_starts() -> Value {
    let mut off = answer();
    off["background"]["active"] = json!(false);
    off["background"]["asks"] = json!(true);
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
        waiting["autoReview"] = json!({"on": on});
        waiting["queued"] = json!({"why": "auto", "place": 2, "asked": asked, "placed": asked});
        assert_eq!(
            words(&waiting, &nothing_starts()),
            offered,
            "switch on: {on}, asked: {asked}"
        );
    }
}
