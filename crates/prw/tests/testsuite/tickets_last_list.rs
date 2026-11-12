//! My tickets shows the last list at once, end to end over the server: a kept read answers with its time (and
//! "checking" while a check runs), the next read updates it in place, no kept read says so, and a failed read keeps the
//! list and says it failed with its time. A search answered with no list of issues is a failed read too.
use crate::common;

use common::ghworld::open_prs;
use common::jiraworld::{base, page, start, SEARCH};
use common::server::Server;
use common::ticketworld::{check, post, ticket, world};
use common::World;
use prw_core::clock;
use serde_json::{json, Value};
use testkit::FakeJira;

const FIRST: &str = "2026-10-30T03:17:00Z";

/// A Jira whose first check lists `first` and every later one `then`.
fn jira_of(first: &[Value], then: &[Value]) -> FakeJira {
    let mut routes = base(first);
    for _ in 0..4 {
        routes.extend([(SEARCH.into(), page(then)), (SEARCH.into(), page(&[]))]);
    }
    start(&routes)
}

/// A sandbox whose first check read `first` at FIRST, its server running.
fn kept_world(jira: &FakeJira) -> (World, Server) {
    let w = world(jira);
    open_prs(&w.s, &[]);
    *w.now.borrow_mut() = FIRST.into();
    let run = w.run(&[], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&w.s, &[]);
    (w, server)
}

/// The check's steps as the loop keeps them: started a minute ago, ended or not.
fn check_steps(w: &World, ended: bool) {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let now = clock::now();
    let round = json!({"startedAt": clock::stamp(now - 60), "endedAt": ended.then(|| clock::stamp(now)),
        "prs": [], "steps": []});
    db.execute(
        "INSERT INTO serve (name, value) VALUES ('check-steps', ?1)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        [round.to_string()],
    )
    .unwrap();
}

fn tab(server: &Server) -> Value {
    server
        .get(&format!("/api/tickets?t={}", server.token))
        .json()
}

fn keys(tab: &Value) -> Vec<String> {
    tab["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["rows"].as_array().unwrap().iter())
        .map(|row| row["key"].as_str().unwrap().to_string())
        .collect()
}

/// "as of HH:MM" for `secs`, as the page shows a read's time.
fn as_of(secs: i64) -> String {
    let minutes = clock::local_minutes(secs);
    format!("as of {:02}:{:02}", minutes / 60, minutes % 60)
}

#[test]
fn a_kept_read_and_a_check_running_answer_with_the_list_and_its_time_at_once() {
    let jira = jira_of(&[ticket("API-1", "One")], &[ticket("API-1", "One")]);
    let (w, server) = kept_world(&jira);
    check_steps(&w, false);
    let got = tab(&server);
    assert_eq!(keys(&got), ["API-1"], "{got}");
    assert_eq!(got["kept"], true, "{got}");
    assert_eq!(got["checking"], true, "{got}");
    assert_eq!(
        got["lastRead"],
        as_of(clock::parse(FIRST).unwrap()),
        "{got}"
    );
    server.stop();
}

#[test]
fn when_the_check_ends_the_list_and_its_time_are_the_new_ones() {
    let jira = jira_of(
        &[ticket("API-1", "One")],
        &[ticket("API-1", "One"), ticket("API-2", "Two")],
    );
    let (w, server) = kept_world(&jira);
    check_steps(&w, false);
    assert_eq!(keys(&tab(&server)), ["API-1"]);
    check_steps(&w, true);
    let (before, got) = (clock::now(), post(&server, "/api/tickets/read", &json!({})));
    assert_eq!(keys(&got), ["API-1", "API-2"], "{got}");
    assert_eq!(got["checking"], false, "{got}");
    let lasted = [as_of(before), as_of(clock::now())];
    assert!(
        lasted.contains(&got["lastRead"].as_str().unwrap().to_string()),
        "{got}"
    );
    server.stop();
}

#[test]
fn a_check_that_never_ended_is_not_checking_for_ever() {
    let jira = jira_of(&[ticket("API-1", "One")], &[ticket("API-1", "One")]);
    let (w, server) = kept_world(&jira);
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let round = json!({"startedAt": clock::stamp(clock::now() - 3 * 3600), "endedAt": null, "prs": [], "steps": []});
    db.execute(
        "INSERT INTO serve (name, value) VALUES ('check-steps', ?1)",
        [round.to_string()],
    )
    .unwrap();
    assert_eq!(tab(&server)["checking"], false);
    server.stop();
}

#[test]
fn with_no_kept_read_the_answer_says_none_was_kept() {
    let jira = jira_of(&[ticket("API-1", "One")], &[ticket("API-1", "One")]);
    let w = world(&jira);
    let server = Server::start(&w.s, &[]);
    let got = tab(&server);
    assert_eq!(got["login"], true, "{got}");
    assert_eq!(got["kept"], false, "{got}");
    assert_eq!(got["groups"], json!([]), "{got}");
    server.stop();
}

#[test]
fn a_failed_check_keeps_the_list_and_says_it_failed_with_its_time() {
    let jira = jira_of(&[ticket("API-1", "One")], &[ticket("API-1", "One")]);
    let (_w, server) = kept_world(&jira);
    drop(jira);
    let (before, got) = (clock::now(), post(&server, "/api/tickets/read", &json!({})));
    assert_eq!(keys(&got), ["API-1"], "{got}");
    assert_eq!(got["kept"], true, "{got}");
    assert_eq!(got["stale"], true, "{got}");
    let said = got["lastRead"].as_str().unwrap();
    let failed = |secs: i64| {
        let minutes = clock::local_minutes(secs);
        format!(
            "Jira did not answer {:02}:{:02} · {}",
            minutes / 60,
            minutes % 60,
            as_of(clock::parse(FIRST).unwrap())
        )
    };
    assert!(
        [failed(before), failed(clock::now())].contains(&said.to_string()),
        "{got}"
    );
    server.stop();
}

#[test]
fn a_search_answered_with_no_list_of_issues_is_a_failed_read_not_an_empty_one() {
    let mut routes = base(&[]);
    routes.retain(|(route, _)| route != SEARCH);
    routes.push((SEARCH.into(), String::new()));
    let jira = start(&routes);
    let w = world(&jira);
    open_prs(&w.s, &[]);
    let said = check(&w, FIRST);
    assert!(said.to_string().contains("no list of issues"), "{said}");
}
