//! "Someone is already on it" (dev/specs/ticket-states.md, decision 3) at every way into Starting, end to end: a
//! subtask whose sibling is done goes to Not yours when a PR of yours already names it (and to Planning, with a brief
//! that says so, when none does), and Resume and an unclaim refuse with the line saying what was found.
use crate::common;

use common::ghworld::{node, open_prs_with};
use common::gitworld;
use common::jiraworld::issue;
use common::ticketworld::{
    check, check_with, github, jira_of, kept, post, prompt, row, serve, setup, sub, ticket, world,
};
use common::{tag_env, World};
use serde_json::{json, Value};
use testkit::FakeJira;

const LATER: &str = "2026-11-02T09:05:00Z";

/// How many programs the sessions of `tag` started.
fn starts(w: &World, tag: &str) -> usize {
    std::fs::read_to_string(w.log(&format!("{tag}-args")))
        .map_or(0, |text| text.matches('\n').count())
}

/// How many plan sessions `tag` started (the review of the open PR is no plan).
fn plans(w: &World, tag: &str) -> usize {
    std::fs::read_to_string(w.log(&format!("{tag}-args")))
        .map_or(0, |text| text.matches("\"--name\",\"plan-").count())
}

fn moves_of(w: &World, key: &str, event: &str) -> Vec<Value> {
    w.run(&[], "", &["state", "moves", "--json"]).json()["moves"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["key"] == key && one["event"] == event)
        .cloned()
        .collect()
}

/// API-2 is done, API-3 waits for it, and these PRs exist.
fn siblings(prs: &[(u32, &str, &str)]) -> (World, FakeJira, gitworld::Remote) {
    let mine = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("Done", "done"), "API-1"),
        sub("API-3", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    let remote = gitworld::remote(&w.s);
    github(&w, prs);
    for event in ["plan", "written", "build_it", "test", "pr_opened"] {
        let by = if event == "build_it" {
            "you"
        } else {
            "session:t"
        };
        w.run(
            &[],
            "",
            &["state", "move", "step", "API-2", event, "--by", by],
        );
    }
    w.run(
        &[],
        "",
        &[
            "state",
            "move",
            "step",
            "API-3",
            "wait",
            "--by",
            "session:t",
        ],
    );
    (w, jira, remote)
}

#[test]
fn a_sibling_done_with_an_open_pr_of_the_subtask_goes_to_not_yours_and_starts_no_session() {
    let (w, _jira, _remote) = siblings(&[(167, "API-2", "merged"), (138, "API-3", "open")]);
    check_with(&w, "2026-11-02T09:01:00Z", "sib");
    assert_eq!(kept(&w, "API-3")["state"], "not_yours");
    let found = moves_of(&w, "API-3", "on_it");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]["why"]
            .as_str()
            .unwrap()
            .contains("on it by hand: orders #138"),
        "{found:?}"
    );
    assert_eq!(plans(&w, "sib"), 0, "no plan session");
    check_with(&w, LATER, "sib");
    assert_eq!(kept(&w, "API-3")["state"], "not_yours", "it stays");
    assert_eq!(plans(&w, "sib"), 0);
}

#[test]
fn a_sibling_done_with_no_pr_goes_to_planning_and_the_brief_says_it_is_there() {
    let (w, _jira, _remote) = siblings(&[(167, "API-2", "merged")]);
    let said = check_with(&w, "2026-11-02T09:01:00Z", "sib");
    assert_eq!(kept(&w, "API-3")["state"], "plan", "{said:#}");
    let first = prompt(&w, "sib", 0);
    assert!(
        first.contains("already at Planning: skip `prw step API-3 read`"),
        "{first}"
    );
}

#[test]
fn resume_on_a_stopped_ticket_with_an_open_pr_refuses_and_starts_no_session() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "res");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    w.launches("res", 1);
    let stopped = post(&server, "/api/tickets/stop", &json!({"key": "API-5121"}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    github(&w, &[(138, "API-5121", "open")]);
    check(&w, LATER);
    let resumed = post(&server, "/api/tickets/resume", &json!({"key": "API-5121"}));
    assert_eq!(resumed["ok"], false, "{resumed}");
    assert!(
        resumed["message"]
            .as_str()
            .unwrap()
            .contains("on it by hand: orders #138"),
        "{resumed}"
    );
    assert_eq!(kept(&w, "API-5121")["state"], "stopped");
    assert_eq!(starts(&w, "res"), 1, "only the first start");
    server.stop();
}

#[test]
fn an_unclaim_with_a_teammates_pr_refuses_and_the_claim_stays() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "unc");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    let (args, log) = (w.log("unc-args"), w.log("unc"));
    let [a, b, c] = tag_env(&args, &log);
    let ctl = |word: &str| {
        w.run(
            &[("PR_WATCH_BY", "the board"), a, b, c],
            "",
            &[word, "API-5121"],
        )
    };
    assert_eq!(ctl("claim-ticket").code, 0);
    assert_eq!(kept(&w, "API-5121")["state"], "not_yours");
    let by_ana = (40, node(40, "ana", "API-5121 Do the thing", json!({})));
    open_prs_with(&w.s, &[by_ana], vec![]);
    check(&w, LATER);
    let refused = ctl("unclaim-ticket");
    assert_ne!(refused.code, 0, "{}", refused.out);
    let said = format!("{}{}", refused.out, refused.err);
    assert!(said.contains("PR #40 by ana"), "{said}");
    assert!(
        ctl("claim-ticket").out.contains("claimed already"),
        "the claim stays"
    );
    assert_eq!(kept(&w, "API-5121")["state"], "not_yours");
    server.stop();
}

#[test]
fn giving_back_a_ticket_with_your_own_pr_goes_to_pr_open_and_starts_no_plan() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "giv");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    let (args, log) = (w.log("giv-args"), w.log("giv"));
    let [a, b, c] = tag_env(&args, &log);
    let claimed = w.run(
        &[("PR_WATCH_BY", "the board"), a, b, c],
        "",
        &["claim-ticket", "API-5121"],
    );
    assert_eq!(claimed.code, 0);
    github(&w, &[(138, "API-5121", "open")]);
    check(&w, LATER);
    let before = plans(&w, "giv");
    let gave = post(&server, "/api/tickets/unclaim", &json!({"key": "API-5121"}));
    assert_eq!(gave["ok"], true, "{gave}");
    assert_eq!(kept(&w, "API-5121")["state"], "pr");
    let moved = moves_of(&w, "API-5121", "pr_opened");
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert_eq!(moved.last().unwrap()["by"], "you");
    assert_eq!(plans(&w, "giv"), before, "no plan session starts");
    let again = w.run(&[], "", &["unclaim-ticket", "API-5121"]);
    assert!(again.out.contains("nobody claimed it"), "{}", again.out);
    server.stop();
}

#[test]
fn a_claimed_ticket_whose_only_pr_merged_gets_no_give_back_and_stays_not_yours() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "gim");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    let (args, log) = (w.log("gim-args"), w.log("gim"));
    let [a, b, c] = tag_env(&args, &log);
    let ctl = |word: &str| {
        w.run(
            &[("PR_WATCH_BY", "the board"), a, b, c],
            "",
            &[word, "API-5121"],
        )
    };
    assert_eq!(ctl("claim-ticket").code, 0);
    github(&w, &[(138, "API-5121", "merged")]);
    check(&w, LATER);
    assert_eq!(row(&w, "API-5121")["button"], Value::Null);
    let refused = ctl("unclaim-ticket");
    assert_ne!(refused.code, 0, "{}", refused.out);
    assert!(
        refused.err.contains("until Jira shows Done"),
        "{}",
        refused.err
    );
    assert_eq!(kept(&w, "API-5121")["state"], "not_yours");
    assert!(moves_of(&w, "API-5121", "pr_opened").is_empty());
    assert!(
        ctl("claim-ticket").out.contains("claimed already"),
        "the claim stays"
    );
    server.stop();
}

#[test]
fn giving_back_a_ticket_with_no_pr_goes_to_plan() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "gnp");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    let (args, log) = (w.log("gnp-args"), w.log("gnp"));
    let [a, b, c] = tag_env(&args, &log);
    let ctl = |word: &str| {
        w.run(
            &[("PR_WATCH_BY", "the board"), a, b, c],
            "",
            &[word, "API-5121"],
        )
    };
    assert_eq!(ctl("claim-ticket").code, 0);
    let gave = ctl("unclaim-ticket");
    assert_eq!(gave.code, 0, "{}{}", gave.out, gave.err);
    assert_eq!(kept(&w, "API-5121")["state"], "plan");
    assert_eq!(moves_of(&w, "API-5121", "back_on_it").len(), 1);
    server.stop();
}

/// `prw state move step <key> <event> --by <by>`.
fn step_move(w: &World, key: &str, event: &str, by: &str) -> testkit::Run {
    w.run(&[], "", &["state", "move", "step", key, event, "--by", by])
}

/// A started ticket gone to Not yours by a claim: the PR Watch's session on it ends there.
fn claimed_ticket(w: &World, tag: &str) {
    let server = serve(w, tag);
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    server.stop();
    assert_eq!(step_move(w, "API-5121", "claimed", "you").code, 0);
}

#[test]
fn a_ticket_with_a_pr_is_not_moved_into_plan_by_any_sender_and_the_same_ticket_with_none_is() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    claimed_ticket(&w, "door");
    // no PR names it: back on it goes to Planning, and a claim takes it out again
    assert_eq!(step_move(&w, "API-5121", "back_on_it", "you").code, 0);
    assert_eq!(kept(&w, "API-5121")["state"], "plan");
    assert_eq!(step_move(&w, "API-5121", "claimed", "you").code, 0);
    github(&w, &[(138, "API-5121", "open")]);
    check(&w, LATER);
    for (event, by) in [("back_on_it", "you"), ("back_on_it", "check")] {
        let run = step_move(&w, "API-5121", event, by);
        assert_eq!(run.code, 1, "{event} by {by}: {}", run.out);
        let state = kept(&w, "API-5121");
        assert_eq!(state["state"], "not_yours", "it stays");
        assert_eq!(state["parked"], true);
    }
}

#[test]
fn a_move_into_the_session_steps_with_a_pr_on_the_ticket_is_parked_whoever_sends_it() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "door2");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    server.stop();
    assert_eq!(kept(&w, "API-5121")["state"], "read");
    github(&w, &[(138, "API-5121", "open")]);
    check(&w, LATER);
    let run = step_move(&w, "API-5121", "plan", "session:t");
    assert_eq!(run.code, 1, "{}", run.out);
    assert_eq!(kept(&w, "API-5121")["state"], "read", "it stays");
    assert_eq!(kept(&w, "API-5121")["parked"], true);
}

#[test]
fn a_move_that_fails_a_rule_and_a_move_with_no_row_both_park_and_the_lines_tell_them_apart() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    claimed_ticket(&w, "door3");
    github(&w, &[(138, "API-5121", "open")]);
    check(&w, LATER);
    let ruled = step_move(&w, "API-5121", "back_on_it", "you");
    let said = ruled.err.clone();
    assert!(
        said.contains("Planning")
            && said.contains("no plan session while someone is on the ticket"),
        "{said}"
    );
    assert_eq!(kept(&w, "API-5121")["parked"], true);
    // park by hand: lifted by any move that works
    assert_eq!(step_move(&w, "API-5121", "stop", "you").code, 1);
    let norow = step_move(&w, "API-5121", "build_it", "you");
    assert!(norow.err.contains("not a next step"), "{}", norow.err);
    assert!(!norow.err.contains("no plan session"), "{}", norow.err);
    assert!(!said.contains("not a next step"), "{said}");
    assert_eq!(kept(&w, "API-5121")["parked"], true);
}
