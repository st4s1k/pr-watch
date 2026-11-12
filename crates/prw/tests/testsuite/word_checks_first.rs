//! A word of a ticket's session, of a review session or of the judge is parsed in prw-core, and its owner still runs
//! its own checks first: the db opens, a ticket you are on stops `step`, a review word names a repo it does not
//! watch, a PR that is none and a missing session, and the judge looks only at its own session. Only then comes the
//! line of a wrong shape. A word of the review's plan is a review word, and says its line last too. The working
//! hours, the reference repos and the ticket board have no check of their own, so they say it at once. A word of a
//! chat's session checks that its chat is open and its own, and a Ticket chat is asked about a word of the draft, before
//! the line of a wrong shape. `prw` runs as a program.
use crate::common;

use common::chatworld::{open, open_started, serve_at};
use common::reviewsworld;
use common::ticketworld::{say, setup, ticket, T0};
use common::{wait, World};
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str =
    r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const SESSION: (&str, &str) = ("PR_WATCH_BACKGROUND", "ORD-5-orders-168-review");

#[test]
fn a_ticket_you_are_on_stops_a_step_before_the_line_of_its_wrong_shape() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    let wrong = [&["step", "ORD-5"][..], &["question", "ORD-5", "more"]];
    for words in wrong {
        let run = s.prw(words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(run.err.contains("usage: prw claim-ticket"), "{}", run.err);
    }
    let claim = s.prw(&["claim-ticket", "ORD-5"]);
    assert_eq!(claim.code, 0, "{}", claim.err);
    for words in wrong {
        let run = s.prw(words);
        assert_eq!(run.code, 3, "{words:?}: {}", run.err);
        assert!(!run.err.contains("usage:"), "{words:?}: {}", run.err);
    }
    // a word with no ticket to check says its line at once
    let run = s.prw(&["step"]);
    assert_eq!(run.code, 2, "{}", run.err);
}

#[test]
fn a_review_word_checks_its_repo_its_pr_and_its_session_before_the_line_of_its_wrong_shape() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    for (words, code, line) in [
        (
            &["review", "claim", "billing", "x", "more"][..],
            1,
            "billing is not a repo prw watches",
        ),
        (
            &["review", "claim", "orders", "x", "more"],
            1,
            "x is not a PR number",
        ),
        (
            &["review", "claim", "orders", "7", "more"],
            2,
            "this word runs inside a review session",
        ),
        (
            &["review", "claim"],
            2,
            "that is not how prw review is written",
        ),
    ] {
        let run = s.prw(words);
        assert_eq!(run.code, code, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
    let run = s.prw_with(&[SESSION], "", &["review", "claim", "orders", "7", "more"]);
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(
        run.err
            .contains("that is not how prw review claim is written"),
        "{}",
        run.err
    );
}

#[test]
fn the_judge_is_checked_against_its_session_before_the_line_of_a_wrong_shape() {
    let w = World::new(reviewsworld::CONFIG);
    let said = w.start("judge", "watch", &["--ticket", "0a1b2c3d"]);
    let judge = said["id"].as_str().expect("the judge's id").to_string();
    let as_judge = |words: &[&str]| w.run(&[("PR_WATCH_BACKGROUND", &judge)], "", words);
    let other = as_judge(&["watch", "stop", "9f8e7d6c"]);
    assert_eq!(other.code, 2, "{}", other.err);
    assert!(
        other
            .err
            .contains("was started to look at 0a1b2c3d, not 9f8e7d6c"),
        "{}",
        other.err
    );
    let own = as_judge(&["watch", "stop", "0a1b2c3d"]);
    assert_eq!(own.code, 2, "{}", own.err);
    assert!(own.err.contains("prw watch log <session>"), "{}", own.err);
}

#[test]
fn a_db_that_does_not_open_is_said_before_the_line_of_a_wrong_shape() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    std::fs::create_dir_all(s.state().join("pr-watch.db")).expect("a folder where the db goes");
    for words in [
        &["step"][..],
        &["review", "claim"],
        &["watch"],
        &["state", "move"],
        &["state", "done"],
    ] {
        let run = s.prw(words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(
            !run.err.contains("usage:") && !run.err.contains("prw watch log"),
            "{words:?}: {}",
            run.err
        );
        assert!(!run.err.contains("is written"), "{words:?}: {}", run.err);
    }
}

#[test]
fn a_word_of_the_plan_checks_its_repo_its_pr_and_its_session_before_the_line_of_its_wrong_shape() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    for (words, code, line) in [
        (
            &["review", "limit", "billing", "x"][..],
            1,
            "billing is not a repo prw watches",
        ),
        (
            &["review", "limit", "orders", "x"],
            1,
            "x is not a PR number",
        ),
        (
            &["review", "limit", "orders", "7"],
            2,
            "this word runs inside a review session",
        ),
    ] {
        let run = s.prw(words);
        assert_eq!(run.code, code, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
    for (words, line) in [
        (
            &["review", "limit", "orders", "7"][..],
            "that is not how prw review limit is written: prw review ask <repo> <pr> <source> <question>",
        ),
        (
            &["review", "answer", "orders", "7", "one", "yes", "It does."],
            "one is not a number: prw review ask",
        ),
        (
            &["review", "answer", "orders", "7", "4", "yes", "It does."],
            "no question 4: prw review ask",
        ),
    ] {
        let run = s.prw_with(&[SESSION], "", words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
}

#[test]
fn the_hours_the_reference_repos_and_the_ticket_board_say_the_line_of_a_wrong_shape_at_once() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    std::fs::create_dir_all(s.state().join("pr-watch.db")).expect("a folder where the db goes");
    for (words, line) in [
        (
            &["auto-review-hours"][..],
            "usage: auto-review-hours <from> <to> | on | off",
        ),
        (
            &["auto-review-hours", "08:00", "19:00", "on"],
            "usage: auto-review-hours <from> <to> | on | off",
        ),
        (
            &["read", "refs"],
            "usage: prw read refs sync | status | ls <repo> [<dir>]",
        ),
        (
            &["read", "refs", "diff", "arch", "abc1234", "docs"],
            "usage: prw read refs sync | status | ls <repo> [<dir>]",
        ),
        (
            &["ticketboard", "probe"],
            "that is not how prw ticketboard is written: prw ticketboard probe <folder>",
        ),
    ] {
        let run = s.prw(words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
    // a time that is none is refused by the settings, not a wrong shape
    let run = s.prw(&["auto-review-hours", "on", "19:00"]);
    assert_eq!(run.code, 1, "{}", run.err);
}

const DRAFT_USAGE: &str = "usage: prw ticket-draft <chat> set <field>=<value>...";

#[test]
fn a_chat_word_checks_that_its_chat_is_open_before_the_line_of_a_wrong_shape() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    for (words, line) in [
        // a call in a count of words its word does not take says its line at once
        (
            &["chat"][..],
            "usage: prw chat <id> say|ask|changed|working",
        ),
        (
            &["chat", "0a1b2c3d", "say", "one", "two"],
            "usage: prw chat <id> say|ask|changed|working",
        ),
        (&["ticket-draft", "0a1b2c3d"], DRAFT_USAGE),
        // a chat that is not open is said before a kind that is no tool and before a word in a wrong shape
        (
            &["chat", "0a1b2c3d", "plan", "the plan"],
            "chat 0a1b2c3d is not open",
        ),
        (
            &["sessions", "0a1b2c3d", "stop"],
            "chat 0a1b2c3d is not open",
        ),
        (
            &["ticket-draft", "0a1b2c3d", "create"],
            "chat 0a1b2c3d is not an open New ticket or Ticket chat",
        ),
    ] {
        let run = s.prw(words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
}

#[test]
fn an_open_chat_says_the_line_of_a_wrong_shape_after_its_own_checks() {
    const ONLY: &str = "the Ticket chat may only edit its own ticket and its subtasks";
    const BODY: &str = "body takes the markdown in one quoted argument, or one file";
    let (w, _jira) = setup(&[ticket("API-5131", "Add the void flag to orders")]);
    let server = serve_at(&w, "chatwords", T0);
    let own = open_started(&server, "Ticket", json!({"key": "API-5131"}));
    assert!(
        wait(|| w.session(&format!("{own}-chat")).is_some()),
        "the chat's session"
    );
    let new = open(&server, "New ticket", json!({"about": "retry"}));
    let (own_session, new_session) = (format!("{own}-chat"), format!("{new}-chat"));
    let (mine, drafts, other) = (
        own_session.as_str(),
        new_session.as_str(),
        "API-5131-orders-plan",
    );
    let refused = |session: &str, words: &[&str], line: &str| {
        let run = say(&w, (session, "chatwords"), words);
        assert_eq!(run.code, 2, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    };
    for (session, words, line) in [
        (
            mine,
            &["chat", &own, "plan", "the plan"][..],
            "plan is not a tool of this chat; its tools: say, ask, changed, working",
        ),
        (
            mine,
            &["sessions", &own, "stop"],
            "usage: prw sessions <chat> list",
        ),
        (
            mine,
            &["sessions", &own, "read", "story", "--last", "many"],
            "usage: prw sessions <chat> list",
        ),
        // a Ticket chat is asked about the word first: a ticket that is not its own, nothing being edited, a word
        // it never says
        (mine, &["ticket-draft", &own, "edit", "API-9", "more"], ONLY),
        (mine, &["ticket-draft", &own, "show", "more"], ONLY),
        (mine, &["ticket-draft", &own, "body"], ONLY),
        (mine, &["ticket-draft", &own, "needs", "more"], ONLY),
        // its own ticket with more words after it is the line of the wrong shape
        (
            mine,
            &["ticket-draft", &own, "edit", "API-5131", "more"],
            DRAFT_USAGE,
        ),
        // a New ticket chat says the line of each wrong shape
        (drafts, &["ticket-draft", &new, "show", "more"], DRAFT_USAGE),
        (
            drafts,
            &["ticket-draft", &new, "edit", "api-5131"],
            DRAFT_USAGE,
        ),
        (drafts, &["ticket-draft", &new, "set"], DRAFT_USAGE),
        (drafts, &["ticket-draft", &new, "create"], DRAFT_USAGE),
        (drafts, &["ticket-draft", &new, "body"], BODY),
        // a session that is not the chat's own is refused before the line of a wrong shape
        (
            other,
            &["sessions", &own, "stop"],
            "own session runs `prw sessions`",
        ),
        (
            other,
            &["ticket-draft", &new, "create"],
            "own session runs `prw ticket-draft`",
        ),
    ] {
        refused(session, words, line);
    }
    server.stop();
}
