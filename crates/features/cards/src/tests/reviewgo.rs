use prw_answers::reviews::{CardTone, Held, Said};
use prw_types::clock;
use serde_json::{json, Value};

use super::ReviewGo;
use crate::reviewcard::Runs;

const IDLE: Runs = Runs {
    live: false,
    shown: false,
};
const RUNNING: Runs = Runs {
    live: true,
    shown: true,
};

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn answer() -> Value {
    json!({
        "background": {"active": true, "atOnce": {"prs": 1}, "runs": {"prs": []}},
        "autoReview": {"hours": {"from": "09:00", "active": true}},
        "watcher": {"interval": 60, "off": false},
        "repos": [],
    })
}

fn pr() -> Value {
    json!({
        "repo": "api", "number": 212, "title": "Cancel an order", "turn": "author", "head": "abc1234def5678",
        "reason": "Lena asked for a look", "level": "full", "levelWhy": "", "queued": null,
        "background": null, "claim": null, "quiet": null, "review": null,
    })
}

fn go_of<'a>(pr: &'a Value, answer: &'a Value, runs: Runs) -> ReviewGo<'a> {
    ReviewGo::new(pr, answer, runs, now())
}

fn go(pr: &Value) -> Value {
    serde_json::to_value(go_of(pr, &answer(), IDLE).go()).unwrap()
}

fn go_val(pr: &Value, answer: &Value, runs: Runs) -> Value {
    serde_json::to_value(go_of(pr, answer, runs).go()).unwrap()
}

fn queued_val(pr: &Value, answer: &Value, runs: Runs) -> Value {
    serde_json::to_value(go_of(pr, answer, runs).queued()).unwrap()
}

fn quiet_val(pr: &Value, answer: &Value, runs: Runs) -> Value {
    serde_json::to_value(go_of(pr, answer, runs).quiet()).unwrap()
}

fn in_line(place: i64) -> Value {
    let mut one = pr();
    one["queued"] = json!({"why": "auto", "place": place});
    one
}

fn asked(place: i64) -> Value {
    let mut one = in_line(place);
    one["queued"]["asked"] = json!(5);
    one
}

#[test]
fn review_now_asks_only_while_the_pr_switch_is_off() {
    for (on, asks) in [(false, true), (true, false)] {
        let mut one = pr();
        one["autoReview"] = json!({"on": on});
        assert_eq!(go(&one)["asks"], asks, "switch on: {on}");
    }
}

fn words(shown: &Value) -> &str {
    shown["words"].as_str().unwrap_or("")
}

fn with_workers(most: i64, busy: &[&str]) -> Value {
    let mut status = answer();
    status["background"]["atOnce"] = json!({"prs": most});
    status["background"]["runs"] = json!({"prs": busy});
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
    waiting["queued"] = json!({"quietUntil": "2026-11-23T13:00:00Z", "why": "auto"});
    assert_eq!(
        words(&go(&waiting)),
        "Review now",
        "a PR that waits for its author has no wait to skip: Review now"
    );

    let mut hours = pr();
    hours["queued"] = json!({"why": "hours", "place": 1});
    assert_eq!(
        words(&go(&hours)),
        "Review now",
        "a PR that waits for the review hours starts now"
    );

    let mut comments = pr();
    comments["level"] = json!("comments");
    comments["levelWhy"] = json!("a rule leaves it out");
    let tip = go(&comments)["tip"].as_str().unwrap().to_string();
    assert!(
        tip.contains(
            "Comments only (a rule leaves it out): the review holds the merge while it runs"
        ),
        "{tip}"
    );

    let mut none = pr();
    none["level"] = json!("none");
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

    let mut claimed = pr();
    claimed["claim"] = json!({"session": "35fba710aa"});
    assert!(go(&claimed).is_null(), "another session holds the PR");

    let mut off = answer();
    off["background"]["active"] = json!(false);
    assert!(
        go_of(&pr(), &off, IDLE).go().is_none(),
        "no background review starts by itself"
    );

    off["background"]["asks"] = json!(true);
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
    retry["queued"]["retried"] = json!(true);
    assert!(
        go_of(&retry, &answer(), IDLE).asked(),
        "a retry you sent ahead is queued too"
    );

    let mut placed = asked(1);
    placed["queued"]["placed"] = json!(true);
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
    manual["watcher"]["manual"] = json!(true);
    assert_eq!(
        words(&go_val(&in_line(1), &manual, IDLE)),
        "Go first",
        "in Manual nothing starts by itself"
    );

    let mut hours_off = busy.clone();
    hours_off["autoReview"]["hours"]["active"] = json!(false);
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
    hours_off["autoReview"]["hours"]["active"] = json!(false);
    for look in ["checks", "conflict"] {
        let mut one = in_line(1);
        one["queued"][look] = json!(true);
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
    status["repos"] = json!([{"prs": [
        {"repo": "api", "number": 90, "queued": {"place": 1}},
        {"repo": "api", "number": 91, "queued": {"place": 2, "private": true}},
    ]}]);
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
    manual["watcher"]["manual"] = json!(true);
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
    plan["queued"]["planUntil"] = json!(reset);
    assert_eq!(
        queued_val(&plan, &status, IDLE)["words"],
        format!("Review queued · waits: your plan's limit · goes on about {at}")
    );

    let mut usage = asked(1);
    usage["queued"]["usageWait"] =
        json!({"limit": "week budget", "until": reset, "prompt": "run it for me"});
    let queued = go_of(&usage, &status, IDLE).queued().unwrap();
    assert_eq!(
        queued.words,
        format!("Review queued · Waits: week budget · {at}")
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

    let mut held = status.clone();
    held["background"]["held"] = json!({"api#212": {"why": "its checkout is dirty"}});
    held["background"]["failing"] = json!({"why": "tmux is not installed"});
    assert_eq!(
        queued_val(&asked(1), &held, IDLE)["words"],
        "Review queued · can't start yet: its checkout is dirty",
        "its own start's why comes before every PR's"
    );

    let mut failing = status.clone();
    failing["background"]["failing"] = json!({"why": "tmux is not installed"});
    assert_eq!(
        queued_val(&asked(1), &failing, IDLE)["words"],
        "Review queued · can't start yet: tmux is not installed"
    );
    failing["background"]["runs"] = json!({"prs": ["web#7"]});
    failing["background"]["atOnce"] = json!({"prs": 1});
    assert_eq!(
        queued_val(&asked(1), &failing, IDLE)["words"],
        "Review queued · starts after web #7",
        "every PR's failure is said only while nothing runs"
    );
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

    one["move"] = json!(true);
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
    one["section"] = json!("in_review");
    one["tag"] = json!({"words": "Queued", "tone": "muted"});
    assert_eq!(
        go_of(&one, &answer(), IDLE).stamp(),
        "in_review Queued abc1234def5678 Lena asked for a look true"
    );
    one["queued"] = Value::Null;
    one["head"] = json!("fff0000");
    assert_eq!(
        go_of(&one, &answer(), IDLE).stamp(),
        "in_review Queued fff0000 Lena asked for a look false",
        "a push, a pass or a new limit changes it"
    );
}
