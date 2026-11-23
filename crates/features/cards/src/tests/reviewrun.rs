use prw_core::action::ButtonWord;
use prw_core::clock;
use serde_json::{json, Value};

use super::ReviewRun;

const QUEUED: &str = "2026-11-02T11:15:00Z";
const NAMES: [&str; 9] = [
    "Next check",
    "Queue",
    "Get code",
    "Lock",
    "Ticket",
    "Code",
    "Find",
    "Comments",
    "Verdict",
];

fn now() -> i64 {
    clock::parse("2026-11-02T11:19:00Z").unwrap()
}

/// The six steps `Runs::progress` gives, by state, with `why` on a skipped one.
fn six(states: [&str; 6]) -> Value {
    let names = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"];
    let steps: Vec<Value> = names
        .iter()
        .zip(states)
        .map(|(name, state)| {
            let why = (state == "skipped").then_some("a private review: no lock on GitHub");
            json!({"name": name, "what": format!("what {name} does"), "state": state, "why": why})
        })
        .collect();
    json!({"step": 3, "of": 6, "name": "Code", "detail": "Code · reading 4 files", "steps": steps})
}

/// A running review of `api` #230 at Code, queued and begun at 11:15.
fn running() -> Value {
    json!({
        "repo": "api", "number": 230, "head": "5baf4e2c0a1b2c3d4e5f60718293a4b5c6d7e8f9",
        "background": {
            "phase": "reviewing", "queuedAt": QUEUED, "begunAt": QUEUED,
            "progress": six(["done", "done", "working", "waiting", "waiting", "waiting"]),
        },
    })
}

fn states(steps: &Value) -> Vec<&str> {
    steps
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["state"].as_str().unwrap())
        .collect()
}

fn words(steps: &Value) -> Vec<&str> {
    steps
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["words"].as_str().unwrap())
        .collect()
}

fn presses(pr: &Value, mine: bool) -> Vec<String> {
    let given = ReviewRun::presses(pr, mine);
    let given = given.as_array().unwrap();
    given
        .iter()
        .map(|press| press["words"].as_str().unwrap().to_string())
        .collect()
}

fn with_background(extra: Value) -> Value {
    let mut pr = running();
    for (key, value) in extra.as_object().unwrap() {
        pr["background"][key] = value.clone();
    }
    pr
}

#[test]
fn a_running_review_gives_nine_steps_in_order() {
    let steps = ReviewRun::steps(&running(), now());
    let names: Vec<&str> = steps
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, NAMES);
    assert_eq!(
        states(&steps),
        ["done", "done", "done", "done", "done", "now", "wait", "wait", "wait"]
    );
    let at = clock::parse(QUEUED).unwrap();
    let seen = format!("seen {}", clock::local_time(at));
    let said = words(&steps);
    assert_eq!(&said[..3], [seen.as_str(), "waited 0 s", "5baf4e2"]);
    assert_eq!(
        said[5], "reading 4 files",
        "the running step says its own words"
    );
}

#[test]
fn the_running_step_says_what_it_does_when_the_lock_says_nothing() {
    let mut pr = running();
    pr["background"]["progress"]["detail"] = json!("");
    let steps = ReviewRun::steps(&pr, now());
    assert_eq!(words(&steps)[5], "what Code does");
}

#[test]
fn a_step_never_entered_says_why() {
    let mut pr = running();
    pr["background"]["progress"] = six([
        "skipped", "done", "working", "waiting", "skipped", "skipped",
    ]);
    let steps = ReviewRun::steps(&pr, now());
    assert_eq!(
        states(&steps),
        ["done", "done", "done", "skip", "done", "now", "wait", "skip", "skip"]
    );
    assert_eq!(words(&steps)[3], "a private review: no lock on GitHub");
}

#[test]
fn a_paused_review_holds_its_step() {
    for held in [json!({"paused": QUEUED}), json!({"pausing": true})] {
        let steps = ReviewRun::steps(&with_background(held), now());
        assert_eq!(
            states(&steps),
            ["done", "done", "done", "done", "done", "held", "wait", "wait", "wait"]
        );
    }
    // Paused before its first step: Get code is what waits, so it is the held one.
    for held in [json!({"paused": QUEUED}), json!({"pausing": true})] {
        let mut pr = with_background(held);
        pr["background"].as_object_mut().unwrap().remove("progress");
        let steps = ReviewRun::steps(&pr, now());
        assert_eq!(
            states(&steps),
            ["done", "done", "held", "wait", "wait", "wait", "wait", "wait", "wait"]
        );
    }
}

#[test]
fn a_review_before_its_first_step_is_getting_its_code() {
    let mut pr = running();
    pr["background"].as_object_mut().unwrap().remove("progress");
    let steps = ReviewRun::steps(&pr, now());
    assert_eq!(
        states(&steps),
        ["done", "done", "now", "wait", "wait", "wait", "wait", "wait", "wait"]
    );
    assert_eq!(words(&steps)[2], "starting the reviewer");
}

#[test]
fn a_stamp_it_lacks_leaves_its_words_empty_never_seen_alone() {
    let mut pr = running();
    pr["background"].as_object_mut().unwrap().remove("queuedAt");
    let steps = ReviewRun::steps(&pr, now());
    assert_eq!(&words(&steps)[..2], ["", ""]);
}

#[test]
fn pause_sits_beside_stop_and_a_paused_review_offers_resume() {
    assert_eq!(presses(&running(), true), ["Pause", "Stop"]);
    let paused = with_background(json!({"paused": QUEUED}));
    assert_eq!(presses(&paused, true), ["Resume", "Stop"]);
}

#[test]
fn no_pause_while_it_asks_or_pauses() {
    for held in [
        json!({"asking": true}),
        json!({"pausing": true}),
        json!({"ending": true}),
    ] {
        assert_eq!(presses(&with_background(held), true), ["Stop"]);
    }
}

#[test]
fn a_short_pass_has_no_steps_and_no_presses() {
    for short in [json!({"checks": true}), json!({"conflict": true})] {
        let pr = with_background(short);
        assert_eq!(ReviewRun::steps(&pr, now()), json!([]));
        assert_eq!(ReviewRun::presses(&pr, true), json!([]));
    }
}

#[test]
fn no_review_running_has_no_steps_and_no_presses() {
    let pr = json!({"repo": "api", "number": 230, "queued": {"at": QUEUED}});
    assert_eq!(ReviewRun::steps(&pr, now()), json!([]));
    assert_eq!(ReviewRun::presses(&pr, true), json!([]));
}

#[test]
fn the_cards_pause_is_the_queues_press() {
    let given = ReviewRun::presses(&running(), true);
    assert_eq!(given[0]["do"], ButtonWord::ReviewPause.as_str());
    assert_eq!(given[1]["do"], ButtonWord::ReviewStop.as_str());
    let paused = ReviewRun::presses(&with_background(json!({"paused": QUEUED})), true);
    assert_eq!(paused[0]["do"], ButtonWord::ReviewResume.as_str());
}

#[test]
fn stop_asks_first_with_the_private_words() {
    let mine = ReviewRun::presses(&running(), true);
    assert!(mine[0]["ask"].is_null(), "Pause asks nothing");
    let ask = &mine[1]["ask"];
    assert_eq!(ask["title"], "Stop the review of api #230?");
    assert_eq!(
        ask["sub"],
        "Its session closes; nothing of it was on GitHub. Review now on My PRs starts a new private review."
    );
    let theirs = ReviewRun::presses(&running(), false);
    assert_eq!(
        theirs[1]["ask"]["sub"],
        "Its session closes, its claim and its lock come off. It is not tried again by itself: its next event, or Review now on its card, starts a new pass."
    );
}

#[test]
fn a_running_review_names_its_session_for_the_window() {
    let mut pr = running();
    pr["background"]["session"] = json!("review-api-230");
    assert_eq!(
        ReviewRun::session(&pr),
        json!({"id": "review-api-230", "name": "api #230: its review session"})
    );
    pr["background"]["session"] = json!(null);
    assert_eq!(
        ReviewRun::session(&pr),
        Value::Null,
        "a review not yet started has no session to show"
    );
    let idle = json!({"repo": "api", "number": 230, "queued": {"at": QUEUED}});
    assert_eq!(ReviewRun::session(&idle), Value::Null);
}
