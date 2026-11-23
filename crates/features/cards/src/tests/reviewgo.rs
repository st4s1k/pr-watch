use prw_core::clock;
use serde_json::{json, Value};

use super::ReviewGo;
use crate::reviewcard::Runs;

/// No review runs on the PR, and one that runs.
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

/// The status: the background is on, one worker of each queue is free, the hours are on and the watcher checks every
/// minute.
fn answer() -> Value {
    json!({
        "background": {"active": true, "atOnce": {"prs": 1}, "runs": {"prs": []}},
        "autoReview": {"hours": {"from": "09:00", "active": true}},
        "watcher": {"interval": 60, "off": false},
        "repos": [],
    })
}

/// An open PR of someone else that nothing waits on, as the status gives it.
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
    go_of(pr, &answer(), IDLE).go()
}

/// A PR in line for a pass, waiting `place`th, as the status gives it.
fn in_line(place: i64) -> Value {
    let mut one = pr();
    one["queued"] = json!({"why": "auto", "place": place});
    one
}

/// A PR that Review now or Go first put in line.
fn asked(place: i64) -> Value {
    let mut one = in_line(place);
    one["queued"]["asked"] = json!(5);
    one
}

fn words(shown: &Value) -> &str {
    shown["words"].as_str().unwrap_or("")
}

/// The status with `busy` passes of the prs queue running, of `most` at once.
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
        go_of(&pr(), &answer(), RUNNING).go().is_null(),
        "a review runs"
    );

    let mut claimed = pr();
    claimed["claim"] = json!({"session": "35fba710aa"});
    assert!(go(&claimed).is_null(), "another session holds the PR");

    let mut off = answer();
    off["background"]["active"] = json!(false);
    assert!(
        go_of(&pr(), &off, IDLE).go().is_null(),
        "no background review starts by itself"
    );

    off["background"]["asks"] = json!(true);
    assert_eq!(
        words(&go_of(&pr(), &off, IDLE).go()),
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
    assert!(shown["tip"]
        .as_str()
        .unwrap()
        .starts_with("Queued for a background review"));
    assert!(go_of(&one, &answer(), IDLE).asked());

    let mut retry = asked(1);
    retry["queued"]["retried"] = json!(true);
    assert!(
        !go_of(&retry, &answer(), IDLE).asked(),
        "a retry waits last unless Go first sent it"
    );
    retry["queued"]["front"] = json!(true);
    assert!(go_of(&retry, &answer(), IDLE).asked());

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
    let shown = go_of(&in_line(1), &busy, IDLE).go();
    assert_eq!(
        (words(&shown), shown["off"].as_bool()),
        ("Go first", Some(false))
    );
    assert_eq!(shown["do"], "review-now", "Go first is the same press");

    let free = with_workers(2, &["web#7"]);
    assert!(
        go_of(&in_line(1), &free, IDLE).go().is_null(),
        "a free worker takes it at once"
    );
    assert_eq!(
        words(&go_of(&in_line(2), &free, IDLE).go()),
        "Go first",
        "the second waits for the first"
    );

    let mut manual = free.clone();
    manual["watcher"]["interval"] = json!(0);
    assert_eq!(
        words(&go_of(&in_line(1), &manual, IDLE).go()),
        "Go first",
        "in Manual nothing starts by itself"
    );

    let mut hours_off = busy.clone();
    hours_off["autoReview"]["hours"]["active"] = json!(false);
    assert_eq!(
        words(&go_of(&in_line(1), &hours_off, IDLE).go()),
        "Review now",
        "with the hours off it is not in line for a pass"
    );
}

#[test]
fn the_queued_line_names_the_pr_before_it_and_the_workers() {
    let mut status = with_workers(2, &["web#7", "web#8"]);
    status["repos"] = json!([{"prs": [
        {"repo": "api", "number": 90, "queued": {"place": 1}},
        {"repo": "api", "number": 91, "queued": {"place": 2, "private": true}},
    ]}]);
    let queued = go_of(&asked(2), &status, IDLE).queued();
    assert_eq!(
        queued["words"],
        "Review queued · 2nd · starts after api #90 · 2 workers, both busy"
    );
    assert_eq!(queued["spin"], false);

    let status = with_workers(1, &["web#7"]);
    assert_eq!(
        go_of(&asked(1), &status, IDLE).queued()["words"],
        "Review queued · starts after web #7",
        "first in line: it starts after the pass that runs"
    );

    let mut manual = status.clone();
    manual["watcher"]["interval"] = json!(0);
    assert_eq!(
        go_of(&asked(1), &manual, IDLE).queued()["words"],
        "Review queued · starts at the first Check now after web #7"
    );

    let mut front = asked(1);
    front["queued"]["front"] = json!(true);
    assert_eq!(
        go_of(&front, &status, IDLE).queued()["words"],
        "Review queued · you sent it to the front · starts after web #7"
    );

    assert_eq!(
        go_of(&asked(3), &status, IDLE).queued()["words"],
        "Review queued · 3rd · starts after the one before it",
        "no PR of the queue is third: the one before it"
    );
}

#[test]
fn the_queued_line_says_a_limit_a_folder_and_a_held_start() {
    let status = answer();
    let reset = clock::stamp(now() + 3600);
    let at = clock::when(clock::parse(&reset).unwrap(), now());

    let mut plan = asked(1);
    plan["queued"]["planUntil"] = json!(reset);
    assert_eq!(
        go_of(&plan, &status, IDLE).queued()["words"],
        format!("Review queued · waits: your plan's limit · goes on about {at}")
    );

    let mut usage = asked(1);
    usage["queued"]["usageWait"] =
        json!({"limit": "week budget", "until": reset, "prompt": "run it for me"});
    let queued = go_of(&usage, &status, IDLE).queued();
    assert_eq!(
        queued["words"],
        format!("Review queued · Waits: week budget · {at}")
    );
    assert_eq!(
        queued["held"],
        json!({
            "prompt": "run it for me",
            "key": "api#212",
            "copy": {
                "words": "Copy as prompt",
                "tip": "The line that starts this review in a session of yours, to paste there"
            },
            "mine": {
                "words": "Open in my session",
                "tip": "Your own Claude session on this PR, in your folder of api, started with that line"
            }
        }),
        "a limit's start can be carried on in a session of yours, with the words of both"
    );
    assert!(go_of(&plan, &status, IDLE).queued()["held"].is_null());

    let mut folder = asked(1);
    folder["queued"]["folderBusy"] = json!("web#77");
    assert_eq!(
        go_of(&folder, &status, IDLE).queued()["words"],
        "Review queued · starts after web #77: one review at a time in api's own folder"
    );

    let mut held = status.clone();
    held["background"]["held"] = json!({"api#212": {"why": "its checkout is dirty"}});
    held["background"]["failing"] = json!({"why": "tmux is not installed"});
    assert_eq!(
        go_of(&asked(1), &held, IDLE).queued()["words"],
        "Review queued · can't start yet: its checkout is dirty",
        "its own start's why comes before every PR's"
    );

    let mut failing = status.clone();
    failing["background"]["failing"] = json!({"why": "tmux is not installed"});
    assert_eq!(
        go_of(&asked(1), &failing, IDLE).queued()["words"],
        "Review queued · can't start yet: tmux is not installed"
    );
    failing["background"]["runs"] = json!({"prs": ["web#7"]});
    failing["background"]["atOnce"] = json!({"prs": 1});
    assert_eq!(
        go_of(&asked(1), &failing, IDLE).queued()["words"],
        "Review queued · starts after web #7",
        "every PR's failure is said only while nothing runs"
    );
}

#[test]
fn with_nothing_to_say_it_is_starting() {
    let queued = go_of(&asked(1), &answer(), IDLE).queued();
    assert_eq!(queued["words"], "Review starting…");
    assert_eq!(
        queued["spin"], true,
        "a free worker takes it: it only turns"
    );
    assert!(queued["held"].is_null());

    assert!(
        go_of(&pr(), &answer(), IDLE).queued().is_null(),
        "no line while nothing was asked"
    );
}

#[test]
fn quiet_move_on_your_turn_ready_and_author_and_back_on_quiet() {
    let mut one = pr();
    assert!(go_of(&one, &answer(), IDLE).quiet().is_null());
    assert!(go_of(&one, &answer(), IDLE).back().is_null());

    one["quiet"] = json!("move");
    let shown = go_of(&one, &answer(), IDLE).quiet();
    assert_eq!(
        (words(&shown), shown["do"].as_str()),
        ("Move to Quiet", Some("quiet-move"))
    );
    assert!(shown["tip"]
        .as_str()
        .unwrap()
        .starts_with("Set this PR aside"));
    assert!(go_of(&one, &answer(), IDLE).back().is_null());

    one["quiet"] = json!("back");
    let shown = go_of(&one, &answer(), IDLE).back();
    assert_eq!(
        (words(&shown), shown["do"].as_str()),
        ("Back to Your turn", Some("quiet-back"))
    );
    assert!(shown["tip"]
        .as_str()
        .unwrap()
        .starts_with("Bring this PR back"));
    assert!(go_of(&one, &answer(), IDLE).quiet().is_null());
}

#[test]
fn the_stamp_joins_what_a_refusal_depends_on() {
    let mut one = in_line(1);
    one["review"] = json!({"text": "next in the background"});
    assert_eq!(
        go_of(&one, &answer(), IDLE).stamp(),
        "author abc1234def5678 Lena asked for a look true next in the background"
    );
    one["queued"] = Value::Null;
    one["head"] = json!("fff0000");
    assert_eq!(
        go_of(&one, &answer(), IDLE).stamp(),
        "author fff0000 Lena asked for a look false next in the background",
        "a push, a pass or a new limit changes it"
    );
}
