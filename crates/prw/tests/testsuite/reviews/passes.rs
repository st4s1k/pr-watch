//! Parity check, part 2 (dev/specs/rust-parity.md): the unsure lines of the reviews group, settled by running prw. This
//! file: the review passes of other people's PRs (queue, holds, news, limits, tools). One small test per behaviour of
//! the old app; a test that fails is ignored and names the item that un-ignores it.
use crate::common;

use common::reviewsworld::{
    bash, card, check, github, reviewed_pr, running, serve, status, CONFIG, T1, T1_5,
};
use common::{wait, World};
use serde_json::{json, Value};
use testkit::Sandbox;

#[test]
fn a_pr_held_by_the_switch_is_taken_again_when_the_switch_goes_on() {
    let w = World::new(CONFIG);
    github(&w);
    w.s.config(&CONFIG.replace(
        "\"on\": true, \"max_lines\"",
        "\"on\": false, \"max_lines\"",
    ));
    check(&w, T1);
    assert!(running(&w).is_empty(), "Automatic review is off");
    // the switch goes on: the same PR, with no new event, is taken at the next check
    w.s.config(CONFIG);
    check(&w, T1_5);
    assert_eq!(running(&w), ["orders-201-review"], "taken again");
}

#[test]
fn a_pr_held_by_the_size_limit_is_taken_again_when_the_limit_is_raised() {
    let w = World::new(CONFIG);
    github(&w);
    w.s.config(&CONFIG.replace("\"max_lines\": 100", "\"max_lines\": 10"));
    check(&w, T1);
    assert!(running(&w).is_empty(), "12 lines are over the limit of 10");
    w.s.config(CONFIG);
    check(&w, T1_5);
    assert_eq!(running(&w), ["orders-201-review"], "taken again");
}

fn turn_of_205(w: &World) -> String {
    let server = serve(w, T1_5);
    let turn = card(&status(&server), 205)["turn"]
        .as_str()
        .unwrap()
        .to_string();
    server.stop();
    turn
}

#[test]
fn a_head_reviewed_with_nothing_new_since_is_not_taken_again() {
    let w = World::new(CONFIG);
    reviewed_pr(&w, json!({}));
    check(&w, T1);
    assert!(running(&w).is_empty(), "no pass for a reviewed head");
    // as the old app reads it: no pass of its own ended here (it keeps a mark per PR), so the PR is still new to it
    assert_eq!(
        turn_of_205(&w),
        "me",
        "no pass ended on it: the old app calls it new"
    );
}

#[test]
fn a_review_may_read_and_search_but_not_browse_or_run_a_command_through_find() {
    let s = Sandbox::new(common::PRW);
    assert_eq!(bash(&s, "gh pr view 12").code, 0);
    assert_eq!(bash(&s, "grep -rn total .").code, 0);
    assert_eq!(bash(&s, "find . -name a.txt").code, 0);
    for refused in [
        "gh browse",
        "find . -delete",
        "find . -name a -exec rm {} +",
    ] {
        let run = bash(&s, refused);
        assert_eq!(run.code, 2, "{refused}: {}", run.err);
    }
}

#[test]
fn a_review_may_not_open_a_page_in_your_browser_with_web() {
    let s = Sandbox::new(common::PRW);
    for refused in [
        "gh pr view 12 --web",
        "gh pr view 12 -w",
        "gh run view 5 --web",
    ] {
        let run = bash(&s, refused);
        assert_eq!(run.code, 2, "{refused} opens a page: {}", run.err);
    }
}

#[test]
fn a_review_session_is_started_in_dont_ask_mode() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let args = w.launched("rev")["args"].clone();
    assert_eq!(
        common::flag(args.as_array().unwrap(), "--permission-mode"),
        "dontAsk"
    );
}

/// The permission rules a review session is started with (its `--settings`).
fn allowed(w: &World) -> Vec<String> {
    let args = w.launched("rev")["args"].clone();
    let settings = common::flag(args.as_array().unwrap(), "--settings");
    let settings: Value = serde_json::from_str(settings).unwrap();
    settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_review_is_started_with_the_skill_and_the_gh_and_git_reads() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let rules = allowed(&w);
    for rule in [
        "Skill(prw-pr-review)",
        "Bash(gh pr view:*)",
        "Bash(git diff:*)",
    ] {
        assert!(rules.contains(&rule.to_string()), "{rule}: {rules:?}");
    }
}

#[test]
fn a_review_may_read_the_public_spec_pages() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let rules = allowed(&w);
    for site in ["swagger.io", "spec.openapis.org"] {
        let rule = format!("WebFetch(domain:{site})");
        assert!(rules.contains(&rule), "{rule}: {rules:?}");
    }
}

#[test]
fn a_pass_that_meets_the_plan_limit_stops_and_waits_for_the_reset() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    assert_eq!(running(&w), ["orders-201-review"]);
    // the session's screen shows Claude Code's own answer
    w.s.prw(&[
        "send",
        "orders-201-review",
        "You've hit your session limit · resets 9pm (Europe/Chisinau)",
    ]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    check(&w, T1_5);
    assert!(
        wait(|| w.state_of("orders-201-review") == "ended"),
        "the pass stops, goes back in its queue and waits for the reset; it is {}",
        w.state_of("orders-201-review")
    );
    let server = serve(&w, T1_5);
    let queued = card(&status(&server), 201)["queued"].clone();
    server.stop();
    assert!(queued["planUntil"].is_string(), "{queued}");
    assert_eq!(queued["held"]["reason"], "plan", "{queued}");
}
