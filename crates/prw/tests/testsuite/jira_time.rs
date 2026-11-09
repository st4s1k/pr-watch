//! Time on Jira subtasks, end to end: `prw` runs as a program in the sandbox with the fake Jira, the fake gh and the
//! fake `claude`. A session's worked time (its Claude log's gaps of 15 minutes or less) is logged on its subtask when
//! the session ends, and up to now before the move to Pending; a fix session's time is split over the tickets of the
//! PRs it pushed; a story gets none; a failed worklog is one line in Errors and is tried again; a move Jira refuses
//! with a 400 names the fields it needs.
use crate::common;

use common::ghworld::{answer, node, open_prs_with};
use common::jiraworld::{issue, page, SEARCH};
use common::ticketworld::{check, jira_with, sub, T0};
use common::{wait, World};
use serde_json::{json, Value};
use testkit::FakeJira;

const WORKLOG: &str = "POST /rest/api/3/issue/API-2/worklog";
const BUILD: &str = "API-2-orders-build";

fn entry(at: &str) -> Value {
    json!({"type": "assistant", "timestamp": format!("2026-11-04T{at}:00.000Z"), "message": {"content": "x"}})
}

/// Claude's log of the session `id` with an entry at each of these times (hours:minutes).
fn log_at(w: &World, id: &str, times: &[&str]) {
    let claude = w.session(id).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();
    let entries: Vec<Value> = times.iter().map(|at| entry(at)).collect();
    w.plant_log(&claude, &entries);
}

fn ends(w: &World, id: &str) {
    assert_eq!(w.s.prw(&["send", id, "quit"]).code, 0);
    // any call that looks for a PR's session reaps the records whose host is gone
    let reaped = || {
        w.s.prw(&["sessions", "tell", "orders#0", "x"]);
        w.state_of(id) == "ended"
    };
    assert!(wait(reaped), "{id} ended");
}

/// The worklogs the fake Jira got: (ticket, seconds, started).
fn logged(jira: &FakeJira) -> Vec<(String, i64, String)> {
    jira.writes()
        .iter()
        .filter(|one| one.path.ends_with("/worklog"))
        .map(|one| {
            let body: Value = serde_json::from_str(&one.body).unwrap();
            (
                one.path.split('/').nth(5).unwrap().to_string(),
                body["timeSpentSeconds"].as_i64().unwrap(),
                body["started"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn parent(key: &str) -> (String, String) {
    (
        format!("GET /rest/api/3/issue/{key}?fields=parent"),
        r#"{"fields": {"parent": {"key": "API-1"}}}"#.into(),
    )
}

/// A world with a subtask API-2 of yours; `more` are its extra Jira routes.
fn world(more: &[(String, String)], pending: bool) -> (World, FakeJira) {
    let mine = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("To Do", "new"), "API-1"),
    ];
    // every ticket that takes a worklog also lists its worklogs (empty unless the test says so): the post reads first
    let lists: Vec<(String, String)> = more
        .iter()
        .filter_map(|(route, _)| route.strip_suffix("/worklog")?.strip_prefix("POST "))
        .map(|issue| {
            (
                format!("GET {issue}/worklog"),
                r#"{"worklogs": []}"#.to_string(),
            )
        })
        .filter(|(list, _)| !more.iter().any(|(route, _)| route == list))
        .collect();
    let routes: Vec<(&str, &str)> = more
        .iter()
        .chain(&lists)
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let jira = jira_with(&mine, &routes);
    let moves = json!({"start": {"status": "—", "how": "auto"},
        "pr": {"status": if pending { "Pending" } else { "—" }, "how": "auto"},
        "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "ask"}});
    let w = World::new(
        &json!({"jira_site": jira.url, "me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}], "tickets": {"jira_moves": moves}})
        .to_string(),
    );
    w.s.jira_login();
    *w.now.borrow_mut() = T0.into();
    (w, jira)
}

fn start(w: &World, tag: &str, kind: &str, ticket: &str, pr: Option<&str>) -> String {
    *w.now.borrow_mut() = "2026-11-04T10:00:00Z".into();
    let folder = w.folder(tag);
    let mut flags = vec![
        "--repo",
        "orders",
        "--ticket",
        ticket,
        "--folder",
        folder.to_str().unwrap(),
    ];
    if let Some(number) = pr {
        flags.extend(["--pr", number]);
    }
    w.start(tag, kind, &flags)["id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The session reports its PR: API-2's step walks to "pr", as its own `step` words do.
fn reported_pr(w: &World) {
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
        ("test", "session:b"),
        ("pr_opened", "session:b"),
    ] {
        let run = w.run(
            &[],
            "",
            &["state", "move", "step", "API-2", event, "--by", by],
        );
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }
}

fn github(w: &World, prs: &[(u32, &str)]) {
    let nodes: Vec<(u32, Value)> = prs
        .iter()
        .map(|(number, ticket)| {
            (
                *number,
                node(*number, "me", &format!("{ticket} Do the thing"), json!({})),
            )
        })
        .collect();
    let none = answer(
        &["api", "graphql"],
        &["refPrefix"],
        json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
    );
    open_prs_with(&w.s, &nodes, vec![none]);
}

fn errors(w: &World) -> String {
    w.s.prw(&["errors", "--json"]).json()["errors"].to_string()
}

fn db(w: &World) -> rusqlite::Connection {
    w.s.prw(&["state", "list", "pr", "--json"]);
    rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap()
}

#[test]
fn a_session_that_ends_logs_its_worked_time_on_its_subtask_once() {
    let (w, jira) = world(
        &[parent("API-2"), (WORKLOG.into(), r#"{"id": "1"}"#.into())],
        false,
    );
    let id = start(&w, "b", "build", "API-2", None);
    assert_eq!(id, BUILD);
    // 10:00 to 10:05 and 10:30 to 10:40 count; the 25 minutes between are a wait
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
    ends(&w, &id);
    assert_eq!(
        logged(&jira),
        [(
            "API-2".to_string(),
            900,
            "2026-11-04T10:00:00.000+0000".to_string()
        )]
    );
    w.sheet();
    assert_eq!(logged(&jira).len(), 1, "time is posted once");
}

#[test]
fn a_session_with_one_entry_or_under_a_minute_logs_nothing() {
    let (w, jira) = world(
        &[parent("API-2"), (WORKLOG.into(), r#"{"id": "1"}"#.into())],
        false,
    );
    let id = start(&w, "b", "build", "API-2", None);
    log_at(&w, &id, &["10:00"]);
    ends(&w, &id);
    w.sheet();
    assert!(logged(&jira).is_empty());
}

#[test]
fn a_story_gets_no_time() {
    let (w, jira) = world(
        &[
            (
                "GET /rest/api/3/issue/API-2?fields=parent".into(),
                r#"{"fields": {}}"#.into(),
            ),
            (WORKLOG.into(), r#"{"id": "1"}"#.into()),
        ],
        false,
    );
    let id = start(&w, "b", "build", "API-2", None);
    log_at(&w, &id, &["10:00", "10:05"]);
    ends(&w, &id);
    assert!(logged(&jira).is_empty(), "no parent: a story");
}

/// The routes of API-2's move to Pending (two transitions), and a world that makes it; `worklogs` are the answers to
/// its worklog posts.
fn pending_world(worklogs: &[&str]) -> (World, FakeJira, common::gitworld::Remote) {
    let transitions = |id: &str, name: &str, to: &str| {
        json!({"transitions": [{"id": id, "name": name, "to": {"name": to, "statusCategory": {"key": "indeterminate"}}}]}).to_string()
    };
    let mut routes = vec![
        parent("API-2"),
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            json!({"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Sub-task"}, "project": {"key": "api"}}})
            .to_string(),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions("11", "Start", "In Progress"),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions("21", "Pend", "Pending"),
        ),
        (
            "POST /rest/api/3/issue/API-2/transitions".into(),
            String::new(),
        ),
        // how the path to Pending is learned: another ticket of the project that stands in progress
        (
            SEARCH.into(),
            page(&[json!({"key": "API-9", "fields": {"status": {"name": "In Progress"}}})]),
        ),
        (
            "GET /rest/api/3/issue/API-9/transitions".into(),
            transitions("21", "Pend", "Pending"),
        ),
    ];
    routes.extend(
        worklogs
            .iter()
            .map(|said| (WORKLOG.to_string(), said.to_string())),
    );
    let (w, jira) = world(&routes, true);
    let remote = common::gitworld::remote(&w.s);
    (w, jira, remote)
}

#[test]
fn the_move_to_pending_logs_the_time_so_far_first_and_the_end_logs_only_the_rest() {
    let (w, jira, _remote) = pending_world(&[r#"{"id": "1"}"#]);
    let id = start(&w, "b", "build", "API-2", None);
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
    reported_pr(&w);
    github(&w, &[(167, "API-2")]);
    let done = check(&w, "2026-11-04T10:41:00Z");
    assert_eq!(done["jira"]["state"], "done", "{done}");
    let order: Vec<String> = jira
        .writes()
        .iter()
        .map(|one| one.path.rsplit('/').next().unwrap().to_string())
        .collect();
    assert_eq!(
        order,
        ["worklog", "transitions", "transitions"],
        "the time first"
    );
    assert_eq!(logged(&jira).len(), 1);

    // a check with no new time posts nothing; the end logs only what came after the mark
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40", "10:46"]);
    ends(&w, &id);
    assert_eq!(
        logged(&jira),
        [
            (
                "API-2".to_string(),
                900,
                "2026-11-04T10:00:00.000+0000".to_string()
            ),
            (
                "API-2".to_string(),
                360,
                "2026-11-04T10:40:00.000+0000".to_string()
            ),
        ]
    );
}

#[test]
fn a_fix_session_splits_its_time_over_the_tickets_of_the_prs_it_pushed_to() {
    let (w, jira) = world(
        &[
            parent("API-4843"),
            parent("API-4844"),
            (
                "POST /rest/api/3/issue/API-4843/worklog".into(),
                r#"{"id": "1"}"#.into(),
            ),
            (
                "POST /rest/api/3/issue/API-4844/worklog".into(),
                r#"{"id": "2"}"#.into(),
            ),
        ],
        false,
    );
    let id = start(&w, "f", "fix", "API-4843", Some("167"));
    let conn = db(&w);
    for (pr, ticket) in [("orders#167", "API-4843"), ("orders#168", "API-4844")] {
        conn.execute(
            "INSERT INTO pictures (tbl, key, at, facts) VALUES ('pr', ?1, 0, ?2)",
            rusqlite::params![pr, json!({"key": pr, "ticket": ticket}).to_string()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO serve (name, value) VALUES (?1, ?2)",
            rusqlite::params![
                format!("note:pushed:{pr}"),
                json!({"sha": "abc", "ids": [], "own": id}).to_string()
            ],
        )
        .unwrap();
    }
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
    ends(&w, &id);
    let started = "2026-11-04T10:00:00.000+0000".to_string();
    assert_eq!(
        logged(&jira),
        [
            ("API-4843".to_string(), 450, started.clone()),
            ("API-4844".to_string(), 450, started)
        ]
    );
}

#[test]
fn a_fix_session_that_pushed_nowhere_logs_all_its_time_on_its_own_ticket() {
    let (w, jira) = world(
        &[
            parent("API-4843"),
            (
                "POST /rest/api/3/issue/API-4843/worklog".into(),
                r#"{"id": "1"}"#.into(),
            ),
        ],
        false,
    );
    let id = start(&w, "f", "fix", "API-4843", Some("167"));
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
    ends(&w, &id);
    assert_eq!(
        logged(&jira)
            .iter()
            .map(|one| (one.0.as_str(), one.1))
            .collect::<Vec<_>>(),
        [("API-4843", 900)]
    );
}

#[test]
fn a_failed_worklog_is_one_line_in_errors_and_the_next_try_posts_the_time() {
    let (w, jira, _remote) =
        pending_world(&[r#"500 {"errorMessages": ["down"]}"#, r#"{"id": "1"}"#]);
    let id = start(&w, "b", "build", "API-2", None);
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
    reported_pr(&w);
    github(&w, &[(167, "API-2")]);
    // the check's worklog fails: one line in Errors, and the move still goes
    let done = check(&w, "2026-11-04T10:41:00Z");
    assert_eq!(done["jira"]["state"], "done", "{done}");
    assert!(
        errors(&w).contains("API-2: its time in Jira failed"),
        "{}",
        errors(&w)
    );
    assert_eq!(logged(&jira).len(), 1, "one attempt at the check");
    // the mark did not move: the end posts the whole time
    ends(&w, &id);
    assert_eq!(logged(&jira).len(), 2, "the failed post and the retry");
    assert_eq!(logged(&jira).last().unwrap().1, 900);
}

#[test]
fn a_move_jira_refuses_with_a_400_names_the_fields_it_needs() {
    let needs = json!({"transitions": [{"id": "21", "fields": {
        "timetracking": {"required": true, "name": "Time spent"},
        "comment": {"required": false, "name": "Comment"}}}]})
    .to_string();
    let jira = FakeJira::start(&[
        (
            "GET /rest/api/3/issue/API-1?fields=status",
            r#"{"fields": {"status": {"name": "In Progress"}}}"#,
        ),
        (
            "GET /rest/api/3/issue/API-1/transitions",
            r#"{"transitions": [{"id": "21", "name": "Pend", "to": {"name": "Pending"}}]}"#,
        ),
        (
            "POST /rest/api/3/issue/API-1/transitions",
            r#"400 {"errorMessages": [], "errors": {"timetracking": "Time spent is required"}}"#,
        ),
        (
            "GET /rest/api/3/issue/API-1/transitions?transitionId=21&expand=transitions.fields",
            &needs,
        ),
    ]);
    let s = testkit::Sandbox::new(common::PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let run = s.prw(&["jira", "transition", "API-1", "21"]);
    assert_ne!(run.code, 0);
    assert!(run.err.contains("needs: Time spent"), "{}", run.err);
    assert!(
        !run.err.contains("Comment"),
        "only the required fields: {}",
        run.err
    );
}

#[test]
fn time_jira_already_has_is_not_posted_again_when_the_mark_was_lost() {
    // the post went through, then the mark was not kept (a kill, a failed write): Jira lists the worklog already
    let there = json!({"worklogs": [{"id": "5", "started": "2026-11-04T10:00:00.000+0000",
        "comment": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": format!("Worked by {BUILD} (build)")}]}]}}]});
    let (w, jira) = world(
        &[
            parent("API-2"),
            (
                "GET /rest/api/3/issue/API-2/worklog".into(),
                there.to_string(),
            ),
            (WORKLOG.into(), r#"{"id": "6"}"#.into()),
        ],
        false,
    );
    let id = start(&w, "b", "build", "API-2", None);
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
    ends(&w, &id);
    assert!(
        logged(&jira).is_empty(),
        "the time is there: nothing posted"
    );
    // the mark was written, so the next sheet reads and posts nothing either
    w.sheet();
    assert!(logged(&jira).is_empty());
    let marks: String = db(&w)
        .query_row(
            "select value from serve where name like 'note:worklog:%'",
            [],
            |row| row.get(0),
        )
        .unwrap_or_default();
    assert!(marks.contains("\"upto\""), "the mark is kept: {marks}");
}

#[test]
fn a_worklog_of_another_start_is_posted_even_when_jira_lists_others() {
    let other = json!({"worklogs": [{"id": "5", "started": "2026-11-04T08:00:00.000+0000",
        "comment": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": format!("Worked by {BUILD} (build)")}]}]}}]});
    let (w, jira) = world(
        &[
            parent("API-2"),
            (
                "GET /rest/api/3/issue/API-2/worklog".into(),
                other.to_string(),
            ),
            (WORKLOG.into(), r#"{"id": "6"}"#.into()),
        ],
        false,
    );
    let id = start(&w, "b", "build", "API-2", None);
    log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
    ends(&w, &id);
    assert_eq!(logged(&jira).len(), 1);
}
