//! A ticket whose session ended with no Stop of yours (dev/specs/ticket-states.md, side state Ended), end to end with
//! the fake Jira and claude: the check starts the session again once (Plan on); after a second end the row says "Its
//! session ended", goes amber with one record in Errors, and offers Resume, which takes the same conversation up again.
use crate::common;

use common::ticketworld::{check_with, post, row, say, serve, setup_with, ticket};
use common::wait;
use serde_json::{json, Value};
use testkit::FakeJira;

const KEY: &str = "API-4849";
const ID: (&str, &str) = ("API-4849-orders-plan", "ended");
const AT: &str = "2026-11-02T09:01:00Z";
const LATER: &str = "2026-11-02T09:06:00Z";

fn resume() -> Value {
    json!({"label": "Resume", "act": "start", "primary": false})
}

/// A ticket started by hand (Plan is on, so the check may start sessions again), planning.
fn planning() -> (common::World, common::server::Server, FakeJira) {
    planning_with(&[])
}

/// `planning`, its server and the programs it starts with `more` in their environment.
fn planning_with(more: &[(&str, &str)]) -> (common::World, common::server::Server, FakeJira) {
    let (w, jira) = setup_with(
        &[ticket(KEY, "Add the void flag to orders")],
        json!({"auto_plan": true}),
        None,
    );
    let (args, log) = (w.log(&format!("{}-args", ID.1)), w.log(ID.1));
    let env = [&common::tag_env(&args, &log)[..], more].concat();
    let server = common::server::Server::start(&w.s, &env);
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    w.launches(ID.1, 1);
    assert_eq!(say(&w, ID, &["step", KEY, "plan"]).code, 0);
    (w, server, jira)
}

/// The program of the session quits and its host is gone; no word of it reaches prw.
fn vanishes(w: &common::World) {
    w.s.prw(&["send", ID.0, "quit"]);
    assert!(wait(|| w.sessions().iter().all(|one| one["id"] != ID.0)));
}

fn errors(w: &common::World) -> Vec<Value> {
    w.s.prw(&["errors", "--json"]).json()["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["message"].as_str().unwrap().contains(KEY))
        .cloned()
        .collect()
}

#[test]
fn a_session_that_ended_with_no_stop_is_started_again_once_and_the_second_end_is_yours() {
    let (w, server, _jira) = planning();
    let claude = w.session(ID.0).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();

    // the first end: the check starts it again, with the same conversation, and the row says nothing is wrong
    vanishes(&w);
    check_with(&w, AT, ID.1);
    assert!(wait(|| w.state_of(ID.0) == "working"), "started again");
    let again = w.launches(ID.1, 2).remove(1);
    assert_eq!(
        common::flag(again["args"].as_array().unwrap(), "--resume"),
        claude
    );
    assert_eq!(row(&w, KEY)["now"], Value::Null);
    assert_eq!(row(&w, KEY)["button"], Value::Null);

    // the second end: no third start; the row says it, amber, with Resume; one record, however many checks
    vanishes(&w);
    check_with(&w, LATER, ID.1);
    check_with(&w, "2026-11-02T09:11:00Z", ID.1);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(w.state_of(ID.0), "ended", "not started a third time");
    let drawn = row(&w, KEY);
    assert_eq!(drawn["now"]["text"], "Its session ended");
    assert_eq!(drawn["now"]["tone"], "you");
    assert_eq!(drawn["button"], resume());
    assert_eq!(errors(&w).len(), 1, "{:?}", errors(&w));
    assert_eq!(errors(&w)[0]["count"], 1);

    // Resume takes the same conversation up again; the record clears at the next check
    let pressed = post(&server, "/api/tickets/start", &json!({"key": KEY}));
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert!(wait(|| w.state_of(ID.0) == "working"), "resumed");
    let third = w.launches(ID.1, 3).remove(2);
    assert_eq!(
        common::flag(third["args"].as_array().unwrap(), "--resume"),
        claude
    );
    check_with(&w, "2026-11-02T09:16:00Z", ID.1);
    assert_eq!(row(&w, KEY)["now"], Value::Null);
    assert_eq!(errors(&w).len(), 0, "recovered");
    server.stop();
}

#[test]
fn a_session_whose_end_word_came_twice_is_yours_to_resume_at_once() {
    // the end word started it again (the hook, once); the second left it ended, as API-4849 on 2026-11-05
    let (w, server, _jira) = planning();
    for _ in 0..2 {
        vanishes(&w);
        assert_eq!(w.event(ID.1, ID.0, "end", "").code, 0);
        check_with(&w, AT, ID.1);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(w.state_of(ID.0), "ended");
    assert_eq!(row(&w, KEY)["now"]["text"], "Its session ended");
    assert_eq!(row(&w, KEY)["button"], resume());
    server.stop();
}

/// PR Watch's own idle close is no end "without your Stop" (API-5110 on 2026-11-11): the closed program says its end
/// word, as claude's hook does, and that spends no start; the ticket goes on asking you, with no record.
#[cfg(unix)]
#[test]
fn a_session_closed_idle_with_its_question_open_goes_on_asking_you_with_no_start_and_no_record() {
    // its server on the tests' clock too: the session began at 09:00, not today
    let (w, server, _jira) = planning_with(&[
        ("FAKE_TTY_END_WORD", common::PRW),
        ("PRW_NOW", common::ticketworld::T0),
    ]);
    assert_eq!(say(&w, ID, &["ask", KEY, "Which flag?"]).code, 0);
    assert_eq!(w.event(ID.1, ID.0, "stop", "").code, 0);
    // 31 minutes idle: the check closes it, and its end word comes while it closes
    check_with(&w, "2026-11-02T09:31:00Z", ID.1);
    assert_eq!(w.state_of(ID.0), "ended", "closed: idle too long");
    let said = std::fs::read_to_string(w.log(ID.1)).unwrap_or_default();
    assert!(said.contains("said end"), "the end word came: {said}");
    check_with(&w, "2026-11-02T09:36:00Z", ID.1);
    std::thread::sleep(std::time::Duration::from_millis(300));

    assert_eq!(w.state_of(ID.0), "ended", "not started again");
    let starts = std::fs::read_to_string(w.log(&format!("{}-args", ID.1))).unwrap();
    assert_eq!(starts.lines().count(), 1, "one start, its first: {starts}");
    assert_eq!(errors(&w).len(), 0, "{:?}", errors(&w));
    let drawn = row(&w, KEY);
    assert_eq!(drawn["stage"]["asks"], "Which flag?", "it still asks you");
    assert_eq!(drawn["now"], Value::Null, "no \"Its session ended\"");
    assert_ne!(drawn["button"], resume());
    server.stop();
}

/// Ended is a side state of states 4 to 10: a ticket Jira shows in testing, or one whose PR merged, stays quiet.
#[test]
fn an_ended_session_on_a_ticket_in_testing_or_with_a_merged_pr_stays_quiet() {
    use common::jiraworld::issue;
    let jira = common::ticketworld::jira_of(&[
        issue(
            "API-4850",
            "Add the void flag to orders",
            "Story",
            ("In Testing", "indeterminate"),
            Some("active"),
        ),
        issue(
            "API-4934",
            "Add the audit line to orders",
            "Story",
            ("Verified on Dev", "indeterminate"),
            Some("active"),
        ),
    ]);
    let w = common::ticketworld::world(&jira);
    let _remote = common::gitworld::remote(&w.s);
    common::ticketworld::check(&w, AT);
    common::ticketworld::save_tickets(&w, &jira, json!({"auto_plan": true}), None);
    common::ticketworld::github(&w, &[]);
    let server = serve(&w, ID.1);
    let keys = ["API-4850", "API-4934"];
    for key in keys {
        let said = post(&server, "/api/tickets/start", &json!({"key": key}));
        assert_eq!(said["ok"], true, "{key}: {said}");
    }
    w.launches(ID.1, 2);
    for key in keys {
        let id = format!("{key}-orders-plan");
        assert_eq!(say(&w, (&id, ID.1), &["step", key, "plan"]).code, 0);
        w.s.prw(&["send", &id, "quit"]);
    }
    assert!(wait(|| w.sessions().is_empty()));
    common::ticketworld::github(&w, &[(167, "API-4934", "merged")]);
    check_with(&w, LATER, ID.1);
    check_with(&w, "2026-11-02T09:11:00Z", ID.1);
    std::thread::sleep(std::time::Duration::from_millis(300));

    for key in keys {
        assert_eq!(w.state_of(&format!("{key}-orders-plan")), "ended", "{key}");
        let drawn = row(&w, key);
        assert_ne!(drawn["now"]["text"], "Its session ended", "{key}: {drawn}");
        assert_eq!(drawn["button"], Value::Null, "{key}");
    }
    assert!(w.sessions().is_empty(), "none started again");
    let all = w.s.prw(&["errors", "--json"]).json()["errors"].to_string();
    assert!(
        !all.contains("API-4850") && !all.contains("API-4934"),
        "{all}"
    );
    server.stop();
}

/// API-4934 on 2026-11-06: its PR merged on 2026-10-27, before this store began, so no picture of it is kept and
/// `prs::by_ticket` knows none. Jira's "Verified on Dev" is all the row has: delivered, so no words and no button. A
/// ticket in Pending, as API-4849, whose session ended, still gets both.
#[test]
fn an_ended_session_on_a_delivered_ticket_stays_quiet_with_no_merged_pr_kept() {
    use common::jiraworld::issue;
    let jira = common::ticketworld::jira_of(&[
        issue(
            "API-4849",
            "Add the void flag to orders",
            "Story",
            ("Pending", "indeterminate"),
            Some("active"),
        ),
        issue(
            "API-4934",
            "Add the audit line to orders",
            "Story",
            ("Verified on Dev", "indeterminate"),
            Some("active"),
        ),
    ]);
    let w = common::ticketworld::world(&jira);
    let _remote = common::gitworld::remote(&w.s);
    common::ticketworld::check(&w, AT);
    common::ticketworld::save_tickets(&w, &jira, json!({}), None);
    common::ticketworld::github(&w, &[]);
    let server = serve(&w, ID.1);
    let keys = ["API-4849", "API-4934"];
    for key in keys {
        let said = post(&server, "/api/tickets/start", &json!({"key": key}));
        assert_eq!(said["ok"], true, "{key}: {said}");
    }
    w.launches(ID.1, 2);
    for key in keys {
        let id = format!("{key}-orders-plan");
        assert_eq!(say(&w, (&id, ID.1), &["step", key, "plan"]).code, 0);
        w.s.prw(&["send", &id, "quit"]);
    }
    assert!(wait(|| w.sessions().is_empty()));
    check_with(&w, LATER, ID.1);

    let quiet = row(&w, "API-4934");
    assert_ne!(quiet["now"]["text"], "Its session ended", "{quiet}");
    assert_eq!(quiet["button"], Value::Null, "{quiet}");
    let owed = row(&w, "API-4849");
    assert_eq!(owed["now"]["text"], "Its session ended", "{owed}");
    assert_eq!(owed["button"], resume(), "{owed}");
    let all = w.s.prw(&["errors", "--json"]).json()["errors"].to_string();
    assert!(!all.contains("API-4934"), "{all}");
    server.stop();
}

/// API-4934 on 2026-11-06: its PR merged days ago and its picture is gone, so the ticket looked undelivered.
#[test]
fn an_ended_session_on_a_ticket_whose_merged_pr_is_no_longer_kept_stays_quiet() {
    let (w, server, _jira) = planning();
    common::ticketworld::github(&w, &[(167, KEY, "merged")]);
    check_with(&w, AT, ID.1);
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.execute("DELETE FROM pictures WHERE tbl = 'pr'", [])
        .unwrap();
    common::ticketworld::github(&w, &[]);
    for _ in 0..2 {
        vanishes(&w);
        assert_eq!(w.event(ID.1, ID.0, "end", "").code, 0);
        check_with(&w, LATER, ID.1);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(w.state_of(ID.0), "ended");
    assert_ne!(row(&w, KEY)["now"]["text"], "Its session ended");
    assert_eq!(row(&w, KEY)["button"], Value::Null);
    assert!(errors(&w).is_empty(), "{:?}", errors(&w));
    server.stop();
}

#[test]
fn a_tickets_own_map_runs_blue_only_while_a_session_is_on_it() {
    let (w, server, _jira) = planning();
    let running = |server: &common::server::Server| {
        common::chatworld::get(server, &format!("/api/map?ticket={KEY}"))["now"]["running"].clone()
    };
    assert_eq!(running(&server), true, "its session is alive");

    // the session ends twice with no Stop: Resume is on the row, so the map must not say it runs
    vanishes(&w);
    check_with(&w, AT, ID.1);
    assert!(wait(|| w.state_of(ID.0) == "working"), "started again");
    // the start is not instant: quitting before it registered would leave the new session alive after "ending"
    w.launches(ID.1, 2);
    assert!(wait(|| w.sessions().iter().any(|one| one["id"] == ID.0)));
    assert_eq!(running(&server), true, "started again, so alive");
    vanishes(&w);
    check_with(&w, LATER, ID.1);
    assert_eq!(row(&w, KEY)["button"], resume());
    let map = common::chatworld::get(&server, &format!("/api/map?ticket={KEY}"));
    assert_eq!(map["now"]["state"], "Planning", "{map}");
    assert_eq!(map["now"]["running"], false, "the map is {map}");
}

#[test]
fn a_session_the_watch_closed_is_not_started_again_by_the_check() {
    let (w, server, _jira) = planning();
    let closed = w.run(&[], "", &["watch", "close", ID.0, "it", "loops"]);
    assert_eq!(closed.code, 0, "{}", closed.err);
    assert_eq!(w.state_of(ID.0), "ended");
    check_with(&w, AT, ID.1);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(w.state_of(ID.0), "ended", "the step is parked: your call");
    assert_eq!(w.launches(ID.1, 1).len(), 1, "no second start");
    server.stop();
}
