use prw_answers::reviews::{CardTone, RowKind, RunTone, Said};
use prw_types::clock;
use serde_json::{json, Value};

use super::ReviewRow as Row;
use crate::pageheader::PageHeader;

struct ReviewRow;

impl ReviewRow {
    fn of(pr: &Value, band: &str, now: i64) -> Value {
        serde_json::to_value(Row::of(pr, band, &PageHeader::default(), &json!({}), now)).unwrap()
    }
}

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn pr(section: &str, tag: Option<(&str, &str)>, needs: bool) -> Value {
    json!({
        "repo": "api", "number": 212, "title": "Cancel an order", "section": section,
        "tag": tag.map(|(words, tone)| json!({"words": words, "tone": tone})),
        "needsYou": needs, "move": matches!(section, "review_requested" | "in_review"),
        "url": "https://github.com/acme/api/pull/212", "reason": "Lena asked for a look",
        "activeAt": "2026-11-23T11:00:00Z", "author": "lena", "authorName": "Lena Kim",
        "lines": 40, "ci": {"state": "green"}, "behindMain": null, "staleMain": null,
        "reviewDecision": "", "queued": null, "background": null, "lock": null, "liveLock": false,
    })
}

fn plain(section: &str) -> Value {
    pr(section, None, false)
}

fn tagged(words: &str, tone: &str, needs: bool) -> Value {
    pr("in_review", Some((words, tone)), needs)
}

fn running(quiet: i64) -> Value {
    let mut one = tagged("Reviewing", "blue", false);
    one["liveLock"] = json!(true);
    one["background"] = json!({"phase": "reviewing", "startedAt": clock::stamp(now() - 900)});
    one["lock"] = json!({"changedAt": clock::stamp(now() - quiet), "step": 4, "local": true});
    one
}

#[test]
fn a_row_carries_what_its_line_says() {
    let typed = Row::of(
        &tagged("Changes asked", "muted", false),
        "in_review",
        &PageHeader::default(),
        &json!({}),
        now(),
    );
    let row = serde_json::to_value(&typed).unwrap();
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
    assert_eq!(
        typed.tag,
        Some(Said {
            words: "Changes asked".into(),
            tone: CardTone::Muted,
            tip: String::new(),
        })
    );
    assert!(row.get("canMove").is_none(), "{row}");
}

#[test]
fn a_row_untouched_for_hours_is_old() {
    let mut one = plain("review_requested");
    one["activeAt"] = json!(clock::stamp(now() - clock::AGE_OLD - 60));
    assert_eq!(ReviewRow::of(&one, "review_requested", now())["old"], true);
}

#[test]
fn the_checks_mark_is_green_or_red_and_none_while_they_run() {
    let mark = |state: &str| {
        let mut one = plain("in_review");
        one["ci"] = json!({"state": state});
        ReviewRow::of(&one, "in_review", now())["checks"].clone()
    };
    assert_eq!(mark("green"), "green");
    assert_eq!(mark("red"), "red");
    assert_eq!(mark("running"), "");
    assert_eq!(mark("none"), "");
    assert_eq!(mark("amber"), "");
}

#[test]
fn the_mark_says_whose_move_it_is() {
    assert_eq!(
        ReviewRow::of(&tagged("Stopped", "red", true), "in_review", now())["mark"],
        "fix"
    );
    assert_eq!(
        ReviewRow::of(&tagged("Asks you", "amber", true), "in_review", now())["mark"],
        "you"
    );
    assert_eq!(
        ReviewRow::of(
            &tagged("Ready to approve", "green", true),
            "in_review",
            now()
        )["mark"],
        "you"
    );
    assert_eq!(
        ReviewRow::of(&tagged("Reviewing", "blue", false), "in_review", now())["mark"],
        "run"
    );
    assert_eq!(
        ReviewRow::of(&plain("review_requested"), "review_requested", now())["mark"],
        "you"
    );
    assert_eq!(
        ReviewRow::of(&tagged("Queued", "muted", false), "in_review", now())["mark"],
        "idle"
    );
    assert_eq!(
        ReviewRow::of(&plain("approved"), "approved", now())["mark"],
        "idle"
    );
    assert_eq!(
        ReviewRow::of(&plain("not_reviewed"), "not_reviewed", now())["mark"],
        "idle"
    );
}

#[test]
fn the_author_mark_is_red_only_with_something_to_fix() {
    let mark = |one: &Value| ReviewRow::of(one, "in_review", now())["mark"].clone();
    assert_eq!(
        mark(&tagged("Changes asked", "muted", false)),
        "idle",
        "waiting on the author"
    );

    let mut failing = tagged("Changes asked", "muted", false);
    failing["ci"] = json!({"state": "red"});
    assert_eq!(mark(&failing), "fix", "red checks");

    let mut conflicts = tagged("Changes asked", "muted", false);
    conflicts["behindMain"] = json!({"conflicts": true, "branch": "main"});
    assert_eq!(mark(&conflicts), "fix", "conflicts");

    let mut behind = tagged("Changes asked", "muted", false);
    behind["behindMain"] = json!({"conflicts": false, "behind": 3, "branch": "main"});
    assert_eq!(mark(&behind), "idle", "only behind, nothing to resolve");

    let mut asked = tagged("Changes asked", "muted", false);
    asked["reviewDecision"] = json!("CHANGES_REQUESTED");
    assert_eq!(mark(&asked), "fix", "changes requested");

    let mut stale = tagged("Changes asked", "muted", false);
    stale["staleMain"] = json!({"state": "red", "text": "Stale main: update this branch"});
    assert_eq!(mark(&stale), "fix", "a red Stale main");

    let mut calm = tagged("Changes asked", "muted", false);
    calm["staleMain"] = json!({"state": "green"});
    assert_eq!(mark(&calm), "idle");

    let mut mine = tagged("Asks you", "amber", true);
    mine["ci"] = json!({"state": "red"});
    assert_eq!(
        ReviewRow::of(&mine, "in_review", now())["mark"],
        "you",
        "a PR that asks you stays yours, red or not"
    );
}

#[test]
fn a_running_review_says_so_with_the_age_of_its_lock() {
    let row = ReviewRow::of(&running(30), "in_review", now());
    assert_eq!(row["mark"], "run");
    assert_eq!(row["words"], "Reviewing");
    assert_eq!(row["tone"], "");
    assert_eq!(row["at"], clock::stamp(now() - 30), "since the lock moved");
    assert_eq!(row["old"], false);
}

#[test]
fn a_slow_lock_says_how_long_it_is_quiet() {
    let row = ReviewRow::of(&running(clock::LOCK_SLOW + 20), "in_review", now());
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
    let row = ReviewRow::of(&running(clock::LOCK_STUCK + 5), "in_review", now());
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
    let mut starting = running(0);
    starting["lock"] = Value::Null;
    starting["liveLock"] = json!(false);
    let row = ReviewRow::of(&starting, "in_review", now());
    assert_eq!(row["words"], "Starting in the background");
    assert_eq!(
        row["at"],
        clock::stamp(now() - 900),
        "since its start, as it has no lock"
    );
    assert_eq!(row["tone"], "", "no lock: nothing is stuck");

    let mut asking = tagged("Asks you", "amber", true);
    asking["background"] =
        json!({"phase": "reviewing", "startedAt": clock::stamp(now() - 900), "asking": true});
    let row = ReviewRow::of(&asking, "in_review", now());
    assert_eq!(row["words"], "May be waiting for your answer");
    assert_eq!(row["tone"], "slow");

    let mut live = running(0);
    live["lock"] = json!({"changedAt": clock::stamp(now()), "step": 0, "local": true});
    assert_eq!(
        ReviewRow::of(&live, "in_review", now())["words"],
        "Reviewing"
    );
}

#[test]
fn an_open_question_does_not_slow_a_review_that_holds_its_lock() {
    let mut locked = running(10);
    locked["background"]["asking"] = json!(true);
    let row = ReviewRow::of(&locked, "in_review", now());
    assert_eq!(
        row["words"], "Reviewing",
        "the lock moves: it is not waiting"
    );
    assert_eq!(row["tone"], "");
}

#[test]
fn a_paused_review_says_when_it_goes_on() {
    let mut paused = running(10);
    paused["background"]["paused"] = json!(clock::stamp(now() - 60));
    let row = ReviewRow::of(&paused, "in_review", now());
    assert_eq!(row["words"], "Paused · goes on next");
    assert_eq!(row["tone"], "paused");

    paused["background"]["resume"] = json!(true);
    let row = ReviewRow::of(&paused, "in_review", now());
    assert_eq!(row["words"], "Paused · goes on first");
}

#[test]
fn a_not_reviewed_row_that_runs_is_a_running_row() {
    let mut one = running(20);
    one["section"] = json!("not_reviewed");
    let row = ReviewRow::of(&one, "not_reviewed", now());
    assert_eq!(row["mark"], "run");
    assert_eq!(row["words"], "Reviewing");

    let idle = ReviewRow::of(&plain("not_reviewed"), "not_reviewed", now());
    assert_eq!(idle["mark"], "idle");
    assert_eq!(idle["words"], "Lena asked for a look");
}

#[test]
fn a_row_carries_its_card_and_a_draft_row_has_none() {
    let status = PageHeader::calm();
    let cards = json!({});
    let row = Row::of(
        &tagged("Ready to approve", "green", true),
        "in_review",
        &status,
        &cards,
        now(),
    );
    assert_eq!(
        row.card
            .as_ref()
            .and_then(|c| c.approve.as_ref())
            .map(|a| a.words.as_str()),
        Some("Approve")
    );

    let draft = Row::of(&plain("draft"), "draft", &status, &cards, now());
    assert!(draft.card.is_none(), "a Draft row has no card");
}

#[test]
fn a_running_row_hands_its_running_state_to_its_card() {
    let status = PageHeader::calm();
    let cards = json!({});
    let mut one = running(30);
    one["background"]["progress"] = json!({"steps": [{"name": "Lock", "state": "working"}]});
    let row = Row::of(&one, "in_review", &status, &cards, now());
    assert_eq!(
        row.card
            .as_ref()
            .and_then(|c| c.run.as_ref())
            .map(|r| r.run.steps.len()),
        Some(9)
    );

    let idle = Row::of(
        &tagged("Changes asked", "muted", false),
        "in_review",
        &status,
        &cards,
        now(),
    );
    assert!(
        idle.card.as_ref().and_then(|c| c.run.as_ref()).is_none(),
        "a review that does not run has no steps"
    );
}

#[test]
fn a_row_carries_its_pass_state_and_timestamp() {
    let mut one = tagged("Reviewing", "blue", false);
    one["pass"] = json!({"state": "ended", "since": 1_700_000_000});
    let row = ReviewRow::of(&one, "in_review", now());
    assert_eq!(
        row["pass"],
        json!({"state": "ended", "since": 1_700_000_000})
    );
}

#[test]
fn last_read_reaches_review_row_and_grows_with_now() {
    let mut one = plain("in_review");
    let at = now() - 12 * 60;
    one["lastRead"] = json!(clock::stamp(at));
    let row = ReviewRow::of(&one, "in_review", now());
    assert_eq!(row["lastRead"]["age"], "12 min");
    assert_eq!(row["lastRead"]["when"], clock::when(at, now()));

    let later = ReviewRow::of(&one, "in_review", at + 3600);
    assert_eq!(later["lastRead"]["age"], "1 h");
}

#[test]
fn every_run_tone_a_review_row_builds_is_a_variant() {
    let mut paused = running(10);
    paused["background"]["paused"] = json!(clock::stamp(now() - 60));
    let cases = [
        (running(30), RunTone::Calm, ""),
        (running(clock::LOCK_SLOW + 20), RunTone::Slow, "slow"),
        (running(clock::LOCK_STUCK + 5), RunTone::Stuck, "stuck"),
        (paused, RunTone::Paused, "paused"),
    ];
    for (pr, expected, word) in cases {
        let row = Row::of(&pr, "in_review", &PageHeader::default(), &json!({}), now());
        assert_eq!(row.tone, expected);
        assert_eq!(serde_json::to_value(row.tone).unwrap(), json!(word));
        assert_eq!(
            serde_json::from_value::<RunTone>(json!(word)).unwrap(),
            expected
        );
    }
}

#[test]
fn every_row_kind_a_review_row_builds_is_a_variant() {
    let cases = [
        (
            tagged("Asks you", "amber", true),
            "in_review",
            RowKind::You,
            "you",
        ),
        (
            tagged("Reviewing", "blue", false),
            "in_review",
            RowKind::Run,
            "run",
        ),
        (
            tagged("Stopped", "red", true),
            "in_review",
            RowKind::Fix,
            "fix",
        ),
        (plain("approved"), "approved", RowKind::Idle, "idle"),
    ];
    for (pr, band, expected, word) in cases {
        let row = Row::of(&pr, band, &PageHeader::default(), &json!({}), now());
        assert_eq!(row.mark, expected);
        assert_eq!(serde_json::to_value(row.mark).unwrap(), json!(word));
        assert_eq!(
            serde_json::from_value::<RowKind>(json!(word)).unwrap(),
            expected
        );
    }
}
