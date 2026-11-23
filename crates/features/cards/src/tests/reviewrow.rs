use prw_core::clock;
use serde_json::{json, Value};

use super::ReviewRow as Row;

/// The row of `pr` in `band`, in a status that says nothing: these tests are of the row, and the card is the next module's.
struct ReviewRow;

impl ReviewRow {
    fn of(pr: &Value, band: &str, now: i64) -> Value {
        Row::of(pr, band, &json!({}), now)
    }
}

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

/// An open PR of someone else in `turn`, as the status gives it.
fn pr(turn: &str) -> Value {
    json!({
        "repo": "api", "number": 212, "title": "Cancel an order", "turn": turn,
        "url": "https://github.com/acme/api/pull/212", "reason": "Lena asked for a look",
        "activeAt": "2026-11-23T11:00:00Z", "author": "lena", "authorName": "Lena Kim",
        "lines": 40, "ci": {"state": "green"}, "behindMain": null, "staleMain": null,
        "reviewDecision": "", "queued": null, "background": null, "lock": null, "liveLock": false,
    })
}

/// A review that runs on `pr(turn)`, its lock last changed `quiet` seconds ago.
fn running(turn: &str, quiet: i64) -> Value {
    let mut one = pr(turn);
    one["liveLock"] = json!(true);
    one["background"] = json!({"phase": "reviewing", "startedAt": clock::stamp(now() - 900)});
    one["lock"] = json!({"changedAt": clock::stamp(now() - quiet), "step": 4, "local": true});
    one
}

#[test]
fn a_row_carries_what_its_line_says() {
    let row = ReviewRow::of(&pr("author"), "author", now());
    assert_eq!(row["key"], "api#212");
    assert_eq!(row["repo"], "api");
    assert_eq!(row["number"], 212);
    assert_eq!(row["title"], "Cancel an order");
    assert_eq!(row["url"], "https://github.com/acme/api/pull/212");
    assert_eq!(row["author"], "lena");
    assert_eq!(row["authorName"], "Lena Kim");
    assert_eq!(row["lines"], 40);
    assert_eq!(row["words"], "Lena asked for a look");
    assert_eq!(row["at"], "2026-11-23T11:00:00Z");
    assert_eq!(row["old"], false, "an hour is not old");
    assert_eq!(row["checks"], "green");
}

#[test]
fn a_row_untouched_for_hours_is_old() {
    let mut one = pr("author");
    one["activeAt"] = json!(clock::stamp(now() - clock::AGE_OLD - 60));
    assert_eq!(ReviewRow::of(&one, "author", now())["old"], true);
}

#[test]
fn a_quiet_row_shows_no_age_as_the_page_draws_none() {
    // approved and draft PRs sit in Quiet for days: an age there would turn the band that says "nothing needs you" amber
    let mut one = pr("done");
    one["activeAt"] = json!(clock::stamp(now() - clock::AGE_OLD - 60));
    let row = ReviewRow::of(&one, "done", now());
    assert_eq!(row["at"], Value::Null, "no time on a Quiet row");
    assert_eq!(row["old"], false, "and nothing to turn amber");
    assert_eq!(row["words"], "Lena asked for a look", "its words stay");
}

#[test]
fn the_checks_mark_is_green_or_red_and_none_while_they_run() {
    let mark = |state: &str| {
        let mut one = pr("author");
        one["ci"] = json!({"state": state});
        ReviewRow::of(&one, "author", now())["checks"].clone()
    };
    assert_eq!(mark("green"), "green");
    assert_eq!(mark("red"), "red");
    assert_eq!(mark("running"), "");
    assert_eq!(mark("none"), "");
    assert_eq!(mark("amber"), "");
}

#[test]
fn the_mark_says_whose_move_it_is() {
    let mark = |turn: &str| ReviewRow::of(&pr(turn), turn, now())["mark"].clone();
    assert_eq!(mark("me"), "you");
    assert_eq!(mark("ready"), "you");
    assert_eq!(mark("queued"), "idle");
    assert_eq!(mark("done"), "idle");
    assert_eq!(mark("skipped"), "idle");
}

#[test]
fn the_author_mark_is_red_only_with_something_to_fix() {
    let mark = |one: &Value| ReviewRow::of(one, "author", now())["mark"].clone();
    assert_eq!(mark(&pr("author")), "idle", "waiting on the author");

    let mut failing = pr("author");
    failing["ci"] = json!({"state": "red"});
    assert_eq!(mark(&failing), "fix", "red checks");

    let mut conflicts = pr("author");
    conflicts["behindMain"] = json!({"conflicts": true, "branch": "main"});
    assert_eq!(mark(&conflicts), "fix", "conflicts");

    let mut behind = pr("author");
    behind["behindMain"] = json!({"conflicts": false, "behind": 3, "branch": "main"});
    assert_eq!(mark(&behind), "idle", "only behind, nothing to resolve");

    let mut asked = pr("author");
    asked["reviewDecision"] = json!("CHANGES_REQUESTED");
    assert_eq!(mark(&asked), "fix", "changes requested");

    let mut stale = pr("author");
    stale["staleMain"] = json!({"state": "red", "text": "Stale main: update this branch"});
    assert_eq!(mark(&stale), "fix", "a red Stale main");

    let mut calm = pr("author");
    calm["staleMain"] = json!({"state": "green"});
    assert_eq!(mark(&calm), "idle");

    let mut mine = pr("me");
    mine["ci"] = json!({"state": "red"});
    assert_eq!(
        ReviewRow::of(&mine, "me", now())["mark"],
        "you",
        "a PR for you stays yours, red or not"
    );
}

#[test]
fn a_running_review_says_so_with_the_age_of_its_lock() {
    let row = ReviewRow::of(&running("reviewing", 30), "reviewing", now());
    assert_eq!(row["mark"], "run");
    assert_eq!(row["words"], "Reviewing");
    assert_eq!(row["tone"], "");
    assert_eq!(row["at"], clock::stamp(now() - 30), "since the lock moved");
    assert_eq!(row["old"], false);
}

#[test]
fn a_slow_lock_says_how_long_it_is_quiet() {
    let row = ReviewRow::of(
        &running("reviewing", clock::LOCK_SLOW + 20),
        "reviewing",
        now(),
    );
    assert_eq!(
        row["words"],
        format!(
            "Reviewing · no update {}",
            clock::span(clock::LOCK_SLOW + 20)
        )
    );
    assert_eq!(row["tone"], "slow");
}

#[test]
fn a_stuck_lock_says_so_in_red() {
    let row = ReviewRow::of(
        &running("reviewing", clock::LOCK_STUCK + 5),
        "reviewing",
        now(),
    );
    assert_eq!(
        row["words"],
        format!(
            "Lock stuck: no update for {}",
            clock::span(clock::LOCK_STUCK + 5)
        )
    );
    assert_eq!(row["tone"], "stuck");
    assert_eq!(row["mark"], "run");
}

#[test]
fn a_review_that_has_not_locked_yet_says_how_far_it_is() {
    let mut starting = running("reviewing", 0);
    starting["lock"] = Value::Null;
    starting["liveLock"] = json!(false);
    let row = ReviewRow::of(&starting, "reviewing", now());
    assert_eq!(row["words"], "Starting in the background");
    assert_eq!(
        row["at"],
        clock::stamp(now() - 900),
        "since its start, as it has no lock"
    );
    assert_eq!(row["tone"], "", "no lock: nothing is stuck");

    starting["background"]["asking"] = json!(true);
    let row = ReviewRow::of(&starting, "reviewing", now());
    assert_eq!(row["words"], "May be waiting for your answer");
    assert_eq!(row["tone"], "slow");

    let mut live = running("reviewing", 0);
    live["lock"] = json!({"changedAt": clock::stamp(now()), "step": 0, "local": true});
    assert_eq!(
        ReviewRow::of(&live, "reviewing", now())["words"],
        "Reviewing now"
    );
}

#[test]
fn an_open_question_does_not_slow_a_review_that_holds_its_lock() {
    let mut locked = running("reviewing", 10);
    locked["background"]["asking"] = json!(true);
    let row = ReviewRow::of(&locked, "reviewing", now());
    assert_eq!(
        row["words"], "Reviewing",
        "the lock moves: it is not waiting"
    );
    assert_eq!(row["tone"], "");
}

#[test]
fn a_paused_review_says_when_it_goes_on() {
    let mut paused = running("reviewing", 10);
    paused["background"]["paused"] = json!(clock::stamp(now() - 60));
    let row = ReviewRow::of(&paused, "reviewing", now());
    assert_eq!(row["words"], "Paused · goes on next");
    assert_eq!(row["tone"], "paused");

    paused["background"]["resume"] = json!(true);
    let row = ReviewRow::of(&paused, "reviewing", now());
    assert_eq!(row["words"], "Paused · goes on first");

    let mut pausing = running("reviewing", 10);
    pausing["background"]["pausing"] = json!(true);
    let row = ReviewRow::of(&pausing, "reviewing", now());
    assert_eq!(row["words"], "Pausing after its step");
    assert_eq!(row["tone"], "paused");
}

#[test]
fn a_not_reviewed_row_that_runs_is_a_running_row() {
    let row = ReviewRow::of(&running("skipped", 20), "skipped", now());
    assert_eq!(row["mark"], "run");
    assert_eq!(row["words"], "Reviewing");

    let idle = ReviewRow::of(&pr("skipped"), "skipped", now());
    assert_eq!(idle["mark"], "idle");
    assert_eq!(idle["words"], "Lena asked for a look");
}

#[test]
fn a_row_carries_its_card_and_a_quiet_row_has_none() {
    let status = json!({"background": {"active": true}});
    let row = Row::of(&pr("ready"), "ready", &status, now());
    assert_eq!(row["card"]["approve"]["words"], "Approve");

    let quiet = Row::of(&pr("done"), "done", &status, now());
    assert_eq!(quiet["card"], Value::Null, "a Quiet row has no card");
}

#[test]
fn a_running_row_hands_its_running_state_to_its_card() {
    let status = json!({"background": {"active": true}});
    let mut one = running("reviewing", 30);
    one["background"]["progress"] = json!({"steps": [{"name": "Lock", "state": "working"}]});
    let row = Row::of(&one, "reviewing", &status, now());
    assert_eq!(
        row["card"]["run"]["steps"].as_array().map(Vec::len),
        Some(9)
    );

    let idle = Row::of(&pr("author"), "author", &status, now());
    assert_eq!(
        idle["card"]["run"],
        Value::Null,
        "a review that does not run has no steps"
    );
}

#[test]
fn only_a_quiet_row_held_by_hand_offers_back_to_your_turn() {
    let mut held = pr("done");
    held["quiet"] = json!("back");
    let row = ReviewRow::of(&held, "done", now());
    assert_eq!(row["back"]["words"], "Back to Your turn");
    assert_eq!(row["back"]["do"], "quiet-back");
    assert!(row["card"].is_null(), "a Quiet row has no card");

    assert!(
        ReviewRow::of(&pr("done"), "done", now())["back"].is_null(),
        "a Quiet row of an approved PR has nothing to bring back"
    );
    assert!(
        ReviewRow::of(&held, "author", now())["back"].is_null(),
        "no other row offers it"
    );
}
