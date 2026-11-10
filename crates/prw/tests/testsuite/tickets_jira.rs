//! My tickets and Jira moves, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh. A
//! check reads the sprint's tickets and their statuses; Its PR opens moves a ticket by two transitions to Pending; a
//! status no path reaches moves nothing and the row says why; "Can QA test it: No" moves to Closed at the merge; Ask
//! me puts a question on the row and Move moves it; a failed move is one line in Errors, tried again at the next
//! check; and the fake Jira saw no other write.
use crate::common;

use common::ghworld::{node, open_prs};
use common::jiraworld::{base, board, check, issue, page, sandbox, sandbox_full, start, SEARCH};
use common::server::Server;
use common::shape::reads;
use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

fn transitions(listed: &[(&str, &str, &str, &str)]) -> String {
    let moves: Vec<Value> = listed
        .iter()
        .map(|(id, name, to, category)| json!({"id": id, "name": name, "to": {"name": to, "statusCategory": {"key": category}}}))
        .collect();
    json!({"transitions": moves}).to_string()
}

fn ticket_status(name: &str, category: &str) -> String {
    json!({"fields": {"status": {"name": name, "statusCategory": {"key": category}},
        "issuetype": {"name": "Task"}, "project": {"key": "api"}}})
    .to_string()
}

fn status_comment(says: &str) -> String {
    let text = format!("Status\nCan QA test it: {says}. Only code.");
    json!({"total": 1, "comments": [{"id": "5", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Me"},
        "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]}}]})
    .to_string()
}

fn moves(pr: (&str, &str), merge: (&str, &str), story: (&str, &str)) -> Value {
    let one = |(status, how): (&str, &str)| json!({"status": status, "how": how});
    json!({"start": {"status": "—", "how": "auto"}, "pr": one(pr), "merge": one(merge), "story": one(story)})
}

/// GitHub: your PR 167 for API-2, open or merged.
fn pr(s: &Sandbox, merged: bool) {
    open_prs(
        s,
        &[(
            167,
            node(
                167,
                "me",
                "API-2 Add the thing",
                json!({"merged": merged, "closed": merged}),
            ),
        )],
    );
}

/// API-2's session plans before anyone has a PR on it: the rule keeps a plan session off a ticket someone is on.
fn session_planned(s: &Sandbox) {
    for (event, by) in [("plan", "session:t"), ("written", "session:t")] {
        let run = s.prw(&["state", "move", "step", "API-2", event, "--by", by]);
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }
}

/// API-2's session reports its PR: the step walks to "pr", as the session's own `step` words do.
fn session_opened_pr(s: &Sandbox) {
    for (event, by) in [
        ("build_it", "you"),
        ("test", "session:t"),
        ("pr_opened", "session:t"),
    ] {
        let run = s.prw(&["state", "move", "step", "API-2", event, "--by", by]);
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }
}

fn sent(jira: &FakeJira) -> Vec<(String, String)> {
    jira.writes()
        .iter()
        .map(|one| {
            (
                one.path.clone(),
                serde_json::from_str::<Value>(&one.body).map_or(String::new(), |b| {
                    b["transition"]["id"].as_str().unwrap_or("").to_string()
                }),
            )
        })
        .collect()
}

fn tab(s: &Sandbox) -> Value {
    s.prw(&["tickets", "--json"]).json()
}

fn row<'a>(tab: &'a Value, key: &str) -> &'a Value {
    tab["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["rows"].as_array().unwrap())
        .find(|row| row["key"] == key)
        .unwrap_or_else(|| panic!("{key} is on the tab: {tab:#}"))
}

#[test]
fn an_open_pr_moves_a_ticket_to_pending_only_once_a_session_reported_it() {
    let mine = [issue(
        "API-2",
        "Add the thing",
        "Task",
        ("In Progress", "indeterminate"),
        Some("active"),
    )];
    let mut routes = base(&mine);
    routes.extend([
        (SEARCH.into(), page(&mine)),
        (SEARCH.into(), page(&[])),
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            ticket_status("In Progress", "indeterminate"),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions(&[("21", "Pend", "Pending", "indeterminate")]),
        ),
        (
            "POST /rest/api/3/issue/API-2/transitions".into(),
            String::new(),
        ),
    ]);
    let jira = start(&routes);
    let s = sandbox(
        &jira,
        moves(("Pending", "auto"), ("—", "auto"), ("—", "auto")),
    );
    session_planned(&s);
    pr(&s, false);
    check(&s);
    assert!(
        jira.writes().is_empty(),
        "an open PR with no session of PR Watch moves nothing: {:?}",
        jira.writes()
    );
    session_opened_pr(&s);
    check(&s);
    assert_eq!(
        sent(&jira),
        [(
            "/rest/api/3/issue/API-2/transitions".to_string(),
            "21".to_string()
        )],
        "the session's PR is one transition"
    );
}

#[test]
fn my_tickets_list_the_sprint_and_its_pr_opens_moves_a_ticket_by_two_transitions() {
    let mine = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        issue(
            "API-2",
            "Add the thing",
            "Task",
            ("To Do", "new"),
            Some("active"),
        ),
        issue(
            "API-3",
            "Done thing",
            "Task",
            ("Done", "done"),
            Some("active"),
        ),
    ];
    let mut routes = base(&mine);
    routes.extend([
        (
            SEARCH.into(),
            page(&[json!({"key": "API-9", "fields": {"status": {"name": "In Progress"}}})]),
        ),
        // the next check reads the same two pages again
        (SEARCH.into(), page(&mine)),
        (SEARCH.into(), page(&[])),
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            ticket_status("To Do", "new"),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions(&[("11", "Start", "In Progress", "indeterminate")]),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions(&[("21", "Pend", "Pending", "indeterminate")]),
        ),
        (
            "GET /rest/api/3/issue/API-9/transitions".into(),
            transitions(&[("21", "Pend", "Pending", "indeterminate")]),
        ),
        (
            "POST /rest/api/3/issue/API-2/transitions".into(),
            String::new(),
        ),
    ]);
    let jira = start(&routes);
    let s = sandbox(
        &jira,
        moves(
            ("Pending", "auto"),
            ("Closed", "auto"),
            ("Ready to Test", "ask"),
        ),
    );
    session_planned(&s);
    pr(&s, false);
    session_opened_pr(&s);

    let done = check(&s);
    assert_eq!(done["jira"]["state"], "done", "{done}");
    // two transitions, one after the other, and no other write
    assert_eq!(
        sent(&jira),
        [
            (
                "/rest/api/3/issue/API-2/transitions".to_string(),
                "11".to_string()
            ),
            (
                "/rest/api/3/issue/API-2/transitions".to_string(),
                "21".to_string()
            ),
        ]
    );
    // My tickets lists the sprint's tickets with their statuses
    let shown = tab(&s);
    reads(&shown, "tickets");
    assert_eq!(shown["groups"][0]["title"], "Sprint 42");
    assert_eq!(row(&shown, "API-1")["status"], "In Progress");
    assert_eq!(
        row(&shown, "API-2")["now"]["text"],
        "#167 open · waits for GitHub"
    );
    assert_eq!(row(&shown, "API-3")["status"], "Done");
    assert_eq!(row(&shown, "API-2")["points"], "3 pts");
    // the point is final: the next check moves nothing more
    check(&s);
    assert_eq!(jira.writes().len(), 2);
    // the same through the page's addresses
    let server = Server::start(&s, &[]);
    reads(
        &server.api("GET", "/api/tickets", &json!({})).json(),
        "tickets",
    );
    reads(
        &server
            .api("GET", "/api/tickets/groups?keys=API-2,API-7", &json!({}))
            .json(),
        "ticketgroups",
    );
    let groups = server
        .api("GET", "/api/tickets/groups?keys=API-2,API-7", &json!({}))
        .json();
    assert_eq!(groups["tickets"]["API-2"]["listed"], true);
    assert_eq!(groups["tickets"]["API-7"]["listed"], false);
    reads(
        &server
            .api("GET", "/api/tickets/jiramoves", &json!({}))
            .json(),
        "jiramoves",
    );
    let shown = server
        .api("POST", "/api/tickets/jiramoves/read", &json!({}))
        .json();
    assert_eq!(
        shown["names"],
        json!([
            "To Do",
            "In Progress",
            "Pending",
            "Ready to Test",
            "Verified on Dev",
            "Closed",
            "Blocked"
        ])
    );
    assert_eq!(
        shown["rows"]["pr"],
        json!({"status": "Pending", "how": "auto"})
    );
    server.stop();
}

#[test]
fn a_status_no_path_reaches_moves_nothing_and_the_row_says_why() {
    let mut routes = base(&[issue(
        "API-2",
        "Add the thing",
        "Task",
        ("To Do", "new"),
        Some("active"),
    )]);
    routes.extend([
        (
            SEARCH.into(),
            page(&[json!({"key": "API-9", "fields": {"status": {"name": "In Progress"}}})]),
        ),
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            ticket_status("To Do", "new"),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions(&[("11", "Start", "In Progress", "indeterminate")]),
        ),
        (
            "GET /rest/api/3/issue/API-9/transitions".into(),
            transitions(&[("12", "Block", "Blocked", "indeterminate")]),
        ),
    ]);
    let jira = start(&routes);
    let s = sandbox(
        &jira,
        moves(
            ("Pending", "auto"),
            ("Closed", "auto"),
            ("Ready to Test", "ask"),
        ),
    );
    session_planned(&s);
    pr(&s, false);
    session_opened_pr(&s);
    check(&s);
    assert!(
        jira.writes().is_empty(),
        "no path: no write: {:?}",
        jira.writes()
    );
    let shown = tab(&s);
    let said = &row(&shown, "API-2")["jira"];
    assert_eq!(said["stuck"], true, "{shown:#}");
    assert_eq!(said["text"], "Jira has no way from To Do to Pending.");
    assert!(said["hover"]
        .as_str()
        .unwrap()
        .contains("Jira offers In Progress from To Do."));
}

#[test]
fn can_qa_test_it_no_goes_to_closed_at_the_merge_never_ready_to_test() {
    for (says, moved) in [("No", "31"), ("Yes", "41")] {
        let mut routes = base(&[issue(
            "API-2",
            "Add the thing",
            "Task",
            ("Pending", "indeterminate"),
            Some("active"),
        )]);
        routes.extend([
            (
                "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
                ticket_status("Pending", "indeterminate"),
            ),
            (
                "GET /rest/api/3/issue/API-2/comment?startAt=0&maxResults=100&orderBy=-created"
                    .into(),
                status_comment(says),
            ),
            (
                "GET /rest/api/3/issue/API-2/transitions".into(),
                transitions(&[
                    ("31", "Close", "Closed", "done"),
                    ("41", "Test", "Ready to Test", "indeterminate"),
                ]),
            ),
            (
                "POST /rest/api/3/issue/API-2/transitions".into(),
                String::new(),
            ),
        ]);
        let jira = start(&routes);
        // the PR opened before: only the story point of its merge is wanted here
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "auto")),
        );
        pr(&s, true);
        check(&s);
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/API-2/transitions".to_string(),
                moved.to_string()
            )],
            "QA says {says}"
        );
    }
}

/// A Task under an epic is a lone ticket, not a subtask of a story: its own comment says No, so it goes to Closed.
#[test]
fn a_task_under_an_epic_is_a_lone_ticket_and_can_qa_test_it_no_closes_it() {
    for how in ["auto", "ask"] {
        let mut task = issue(
            "API-2",
            "Add the thing",
            "Task",
            ("Pending", "indeterminate"),
            Some("active"),
        );
        task["fields"]["parent"] = json!({"key": "API-4199", "fields": {"summary": "The epic"}});
        let mut routes = base(&[task]);
        routes.extend([
            (
                "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
                ticket_status("Pending", "indeterminate"),
            ),
            (
                "GET /rest/api/3/issue/API-2/comment?startAt=0&maxResults=100&orderBy=-created"
                    .into(),
                status_comment("No"),
            ),
            (
                "GET /rest/api/3/issue/API-2/transitions".into(),
                transitions(&[
                    ("31", "Close", "Closed", "done"),
                    ("41", "Test", "Ready to Test", "indeterminate"),
                ]),
            ),
            (
                "POST /rest/api/3/issue/API-2/transitions".into(),
                String::new(),
            ),
        ]);
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("—", "auto"), ("Ready to Test", how)),
        );
        pr(&s, true);
        check(&s);
        if how == "auto" {
            assert_eq!(
                sent(&jira),
                [(
                    "/rest/api/3/issue/API-2/transitions".to_string(),
                    "31".to_string()
                )]
            );
        } else {
            assert!(jira.writes().is_empty(), "Ask me sends nothing yet");
            let shown = tab(&s);
            let asked = &row(&shown, "API-2")["jira"];
            assert!(
                asked["text"]
                    .as_str()
                    .unwrap()
                    .ends_with("Move it to Closed?"),
                "{shown:#}"
            );
        }
    }
}

#[test]
fn ask_me_puts_a_question_on_the_row_and_move_moves_it() {
    let build = |routes: &mut Vec<(String, String)>| {
        routes.extend([
            (
                "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
                ticket_status("To Do", "new"),
            ),
            (
                "GET /rest/api/3/issue/API-2/transitions".into(),
                transitions(&[("21", "Pend", "Pending", "indeterminate")]),
            ),
            (
                "POST /rest/api/3/issue/API-2/transitions".into(),
                String::new(),
            ),
        ]);
    };
    for yes in [false, true] {
        let mine = [issue(
            "API-2",
            "Add the thing",
            "Task",
            ("To Do", "new"),
            Some("active"),
        )];
        let mut routes = base(&mine);
        routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
        build(&mut routes);
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("Pending", "ask"), ("—", "auto"), ("—", "auto")),
        );
        session_planned(&s);
        pr(&s, false);
        session_opened_pr(&s);
        check(&s);
        // Ask me: a question on the row, and nothing sent until you press
        let shown = tab(&s);
        let asked = &row(&shown, "API-2")["jira"];
        assert_eq!(asked["ask"]["point"], "pr", "{shown:#}");
        assert!(asked["text"]
            .as_str()
            .unwrap()
            .ends_with("Move it to Pending?"));
        assert!(jira.writes().is_empty());
        let server = Server::start(&s, &[]);
        let said = server
            .api(
                "POST",
                "/api/tickets/jiramove",
                &json!({"key": "API-2", "point": "pr", "yes": yes}),
            )
            .json();
        assert_eq!(said["ok"], true, "{said}");
        server.stop();
        if yes {
            assert_eq!(
                sent(&jira),
                [(
                    "/rest/api/3/issue/API-2/transitions".to_string(),
                    "21".to_string()
                )]
            );
        } else {
            assert!(jira.writes().is_empty(), "Not now sends nothing");
            check(&s);
            assert!(jira.writes().is_empty(), "and it is not asked again");
        }
    }
}

#[test]
fn a_failed_move_is_one_line_in_errors_and_tried_again_at_the_next_check() {
    let mine = [issue(
        "API-2",
        "Add the thing",
        "Task",
        ("To Do", "new"),
        Some("active"),
    )];
    let mut routes = base(&mine);
    routes.extend([
        (SEARCH.into(), page(&mine)),
        (SEARCH.into(), page(&[])),
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            ticket_status("To Do", "new"),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions(&[("21", "Pend", "Pending", "indeterminate")]),
        ),
        // no route for the POST: Jira answers 404
    ]);
    let jira = start(&routes);
    let s = sandbox(
        &jira,
        moves(("Pending", "auto"), ("—", "auto"), ("—", "auto")),
    );
    session_planned(&s);
    pr(&s, false);
    session_opened_pr(&s);
    check(&s);
    assert_eq!(jira.writes().len(), 1, "one attempt and no other write");
    let errors = move_lines(&s);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("API-2: its move to Pending in Jira failed"),
        "{errors:?}"
    );
    check(&s);
    assert_eq!(
        jira.writes().len(),
        2,
        "tried again at the next check, never kept as done"
    );
    let again = move_lines(&s);
    assert_eq!(again.len(), 1, "still one line: {again:?}");
}

/// The open lines in Errors about API-2's move. Another line (a slow machine can make a check report its own) is not
/// this test's to count.
fn move_lines(s: &Sandbox) -> Vec<String> {
    s.prw(&["errors", "--json"]).json()["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|one| one["message"].as_str())
        .filter(|message| message.starts_with("API-2:"))
        .map(String::from)
        .collect()
}

#[test]
fn with_no_login_the_tab_asks_to_connect_jira_and_no_check_reads_jira() {
    let jira = FakeJira::start(&[]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"me": "me", "jira_site": jira.url, "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string());
    pr(&s, false);
    let done = check(&s);
    assert_eq!(done["jira"]["state"], "skipped");
    let shown = tab(&s);
    assert_eq!(shown["login"], false);
    assert_eq!(shown["note"], "Connect Jira to see your tickets.");
    assert!(jira.seen().is_empty());
}

/// API-2, a Task in sprint 42 at `status`, with a merged PR and the story point asked; the read says `read` (a status).
fn story_world(
    read: &[(&str, &str)],
    live: (&str, &str),
    qa: &[&str],
    with_board: bool,
) -> (FakeJira, Sandbox) {
    let mut routes = base(&[issue(
        "API-2",
        "Add the thing",
        "Task",
        read[0],
        Some("active"),
    )]);
    for later in &read[1..] {
        routes.extend([
            (
                SEARCH.into(),
                page(&[issue(
                    "API-2",
                    "Add the thing",
                    "Task",
                    *later,
                    Some("active"),
                )]),
            ),
            (SEARCH.into(), page(&[])),
        ]);
    }
    routes.push((
        "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
        ticket_status(live.0, live.1),
    ));
    for says in qa {
        let body = if *says == "fail" {
            "500 {}".to_string()
        } else {
            status_comment(says)
        };
        routes.push((
            "GET /rest/api/3/issue/API-2/comment?startAt=0&maxResults=100&orderBy=-created".into(),
            body,
        ));
    }
    routes.extend([
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions(&[
                ("41", "Test", "Ready to Test", "indeterminate"),
                ("31", "Close", "Closed", "done"),
            ]),
        ),
        (
            "POST /rest/api/3/issue/API-2/transitions".into(),
            String::new(),
        ),
    ]);
    if with_board {
        routes.extend(board());
    }
    let jira = start(&routes);
    let s = sandbox(
        &jira,
        moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "ask")),
    );
    pr(&s, true);
    (jira, s)
}

#[test]
fn a_ticket_at_or_past_its_target_is_not_asked() {
    for (at, category, board, asks) in [
        ("Verified on Dev", "indeterminate", true, false),
        ("Ready to Test", "indeterminate", true, false),
        ("Pending", "indeterminate", true, true),
        ("Blocked", "indeterminate", true, true),
        ("Verified on Dev", "indeterminate", false, true),
    ] {
        let (jira, s) = story_world(&[(at, category)], (at, category), &["Yes"], board);
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "API-2")["jira"];
        assert_eq!(
            said["ask"]["point"] == "story",
            asks,
            "{at}, board {board}: {shown:#}"
        );
        if asks {
            assert!(said["text"]
                .as_str()
                .unwrap()
                .ends_with("Move it to Ready to Test?"));
        } else {
            assert!(
                said.is_null() || said["text"].as_str().unwrap_or("").is_empty(),
                "{at}: {said}"
            );
        }
        assert!(jira.writes().is_empty());
    }
}

#[test]
fn an_open_question_goes_when_the_ticket_is_done() {
    let (jira, s) = story_world(
        &[("Pending", "indeterminate"), ("Closed", "done")],
        ("Closed", "done"),
        &["Yes"],
        true,
    );
    check(&s);
    assert_eq!(row(&tab(&s), "API-2")["jira"]["ask"]["point"], "story");
    check(&s);
    let shown = tab(&s);
    let said = &row(&shown, "API-2")["jira"];
    assert!(
        said.is_null() || (said["ask"].is_null() && said["text"].as_str().unwrap_or("").is_empty()),
        "{shown:#}"
    );
    assert!(jira.writes().is_empty());
}

#[test]
fn move_on_a_ticket_past_its_target_moves_nothing() {
    let (jira, s) = story_world(
        &[("Pending", "indeterminate")],
        ("Verified on Dev", "indeterminate"),
        &["Yes"],
        true,
    );
    check(&s);
    let server = Server::start(&s, &[]);
    let said = server
        .api(
            "POST",
            "/api/tickets/jiramove",
            &json!({"key": "API-2", "point": "story", "yes": true}),
        )
        .json();
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert!(jira.writes().is_empty(), "nothing sent");
    assert!(row(&tab(&s), "API-2")["jira"]["ask"].is_null());
}

#[test]
fn an_asked_move_asks_again_when_qa_cannot_test_it() {
    let at = ("Pending", "indeterminate");
    let (_jira, s) = story_world(&[at, at], at, &["Yes", "No"], true);
    check(&s);
    assert!(row(&tab(&s), "API-2")["jira"]["text"]
        .as_str()
        .unwrap()
        .ends_with("Move it to Ready to Test?"));
    let second = check(&s);
    assert!(
        second.to_string().contains("asks to move to Closed"),
        "{second}"
    );
    let shown = tab(&s);
    assert!(
        row(&shown, "API-2")["jira"]["text"]
            .as_str()
            .unwrap()
            .ends_with("Move it to Closed?"),
        "{shown:#}"
    );
}

#[test]
fn an_asked_move_is_left_alone_when_the_qa_note_is_unchanged_or_unread() {
    let at = ("Pending", "indeterminate");
    for (qa, line) in [
        (["Yes", "Yes"], "asks to move"),
        (["Yes", "fail"], "its status comment was not read"),
    ] {
        let (_jira, s) = story_world(&[at, at], at, &qa, true);
        check(&s);
        let second = check(&s).to_string();
        assert_eq!(
            second.contains(line),
            line != "asks to move",
            "{qa:?}: {second}"
        );
        let shown = tab(&s);
        assert!(
            row(&shown, "API-2")["jira"]["text"]
                .as_str()
                .unwrap()
                .ends_with("Move it to Ready to Test?"),
            "{shown:#}"
        );
    }
}

const ASK: (&str, &str) = ("Ready to Test", "ask");

/// A merged PR on API-2, a lone Task (story row) or a subtask of API-1 (merge row), whose rows say `how`; the QA note
/// of the Task, or of its story, says `qa`; `full` is the top Fully automatic switch.
fn full_world(subtask: bool, row: (&str, &str), qa: &str, full: bool) -> (FakeJira, Sandbox) {
    let mut mine = vec![issue(
        "API-2",
        "Add the thing",
        if subtask { "Sub-task" } else { "Task" },
        ("Pending", "indeterminate"),
        Some("active"),
    )];
    let comments = if subtask {
        mine[0]["fields"]["parent"] = json!({"key": "API-1", "fields": {"summary": "The story"}});
        mine.push(issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ));
        "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created"
    } else {
        "GET /rest/api/3/issue/API-2/comment?startAt=0&maxResults=100&orderBy=-created"
    };
    let mut routes = base(&mine);
    routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
    routes.extend([
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            ticket_status("Pending", "indeterminate"),
        ),
        (comments.into(), status_comment(qa)),
        // a second check reads the same again
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            ticket_status("Pending", "indeterminate"),
        ),
        (comments.into(), status_comment(qa)),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            transitions(&[
                ("41", "Test", "Ready to Test", "indeterminate"),
                ("31", "Close", "Closed", "done"),
            ]),
        ),
        (
            "POST /rest/api/3/issue/API-2/transitions".into(),
            String::new(),
        ),
    ]);
    routes.extend(board());
    let jira = start(&routes);
    let (merge, story) = if subtask {
        (row, ("—", "auto"))
    } else {
        (("—", "auto"), row)
    };
    let s = sandbox_full(&jira, moves(("—", "auto"), merge, story), full);
    pr(&s, true);
    (jira, s)
}

fn asked_on_row(s: &Sandbox) -> bool {
    tab(s).to_string().contains("Move it to")
}

#[test]
fn fully_automatic_moves_a_merged_ticket_with_no_ask_whatever_its_row_says() {
    // (subtask, QA says, the transition made)
    for (subtask, qa, moved) in [
        (false, "Yes", "41"),
        (true, "Yes", "41"),
        (false, "No", "31"),
    ] {
        let (jira, s) = full_world(subtask, ASK, qa, true);
        check(&s);
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/API-2/transitions".to_string(),
                moved.to_string()
            )],
            "subtask {subtask}, QA says {qa}"
        );
        assert!(!asked_on_row(&s), "subtask {subtask}, QA says {qa}");
    }
}

#[test]
fn with_fully_automatic_off_the_row_still_asks() {
    let (jira, s) = full_world(false, ASK, "Yes", false);
    check(&s);
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    assert!(asked_on_row(&s));
}

#[test]
fn fully_automatic_leaves_a_row_with_no_move_alone() {
    let (jira, s) = full_world(false, ("—", "ask"), "Yes", true);
    check(&s);
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
}

#[test]
fn a_move_asked_before_fully_automatic_was_turned_on_is_made_at_the_next_check() {
    let (jira, s) = full_world(false, ASK, "Yes", false);
    check(&s);
    assert!(asked_on_row(&s));
    s.config(
        &json!({"me": "me", "jira_site": jira.url, "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"auto_full": true,
                "jira_moves": moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "ask"))}})
        .to_string(),
    );
    check(&s);
    assert_eq!(
        sent(&jira),
        [(
            "/rest/api/3/issue/API-2/transitions".to_string(),
            "41".to_string()
        )]
    );
    assert!(!asked_on_row(&s));
}

#[test]
fn a_no_way_line_goes_once_the_ticket_is_done_or_at_or_past_the_target() {
    for (at, category, board, stays) in [
        ("Closed", "done", true, false),
        ("Verified on Dev", "indeterminate", true, false),
        ("Pending", "indeterminate", true, true),
        ("Blocked", "indeterminate", true, true),
        ("Verified on Dev", "indeterminate", false, true),
    ] {
        let one = (at, category);
        let (jira, s) = story_world(&[one], one, &["Yes"], board);
        s.prw(&["errors", "--json"]);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let note = json!({"key": "API-2", "point": "story", "status": "Ready to Test", "state": "unreachable",
            "said": "Jira has no way from Verified on Dev to Ready to Test.", "why": "", "at": now});
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:jira-move:API-2:story', ?1)",
            rusqlite::params![note.to_string()],
        )
        .unwrap();
        check(&s);
        let state: String = db
            .query_row(
                "SELECT value FROM serve WHERE name = 'note:jira-move:API-2:story'",
                [],
                |one| one.get(0),
            )
            .unwrap();
        let state = serde_json::from_str::<Value>(&state).unwrap()["state"].clone();
        let want = if stays { "unreachable" } else { "declined" };
        assert_eq!(state, want, "{at}, board {board}");
        assert!(jira.writes().is_empty());
    }
}

/// API-2, a subtask in To Do, under API-1 at `story`, whose session planned; the start row says `start`. Two checks read
/// the same sprint.
fn start_world(story: (&str, &str), to: &str) -> (FakeJira, Sandbox) {
    let mut mine = vec![
        issue(
            "API-2",
            "Add the thing",
            "Sub-task",
            ("To Do", "new"),
            Some("active"),
        ),
        issue("API-1", "The story", "Story", story, Some("active")),
    ];
    mine[0]["fields"]["parent"] = json!({"key": "API-1", "fields": {"summary": "The story"}});
    let mut routes = base(&mine);
    routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
    for key in ["API-1", "API-2"] {
        let (name, category) = if key == "API-2" {
            ("To Do", "new")
        } else {
            story
        };
        routes.extend([
            (
                format!("GET /rest/api/3/issue/{key}?fields=status,issuetype,project"),
                ticket_status(name, category),
            ),
            (
                format!("GET /rest/api/3/issue/{key}/transitions"),
                transitions(&[("11", "Start", "In Progress", "indeterminate")]),
            ),
            (
                format!("POST /rest/api/3/issue/{key}/transitions"),
                String::new(),
            ),
        ]);
    }
    routes.extend(board());
    let jira = start(&routes);
    let row = json!({"start": {"status": to, "how": "auto"}, "pr": {"status": "—", "how": "auto"},
        "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "auto"}});
    let s = sandbox(&jira, row);
    session_planned(&s);
    (jira, s)
}

fn started(jira: &FakeJira) -> Vec<String> {
    let mut paths: Vec<String> = sent(jira).into_iter().map(|(path, _)| path).collect();
    paths.sort();
    paths
}

#[test]
fn a_ticket_whose_session_started_and_its_story_in_to_do_move_to_in_progress_once() {
    let (jira, s) = start_world(("To Do", "new"), "In Progress");
    check(&s);
    let both = [
        "/rest/api/3/issue/API-1/transitions",
        "/rest/api/3/issue/API-2/transitions",
    ];
    assert_eq!(started(&jira), both);
    check(&s);
    assert_eq!(started(&jira), both, "the second check moves nothing");
}

#[test]
fn a_story_already_in_progress_is_not_moved_by_its_subtasks_start() {
    let (jira, s) = start_world(("In Progress", "indeterminate"), "In Progress");
    check(&s);
    assert_eq!(started(&jira), ["/rest/api/3/issue/API-2/transitions"]);
}

#[test]
fn with_the_start_row_at_a_dash_a_started_session_moves_nothing() {
    let (jira, s) = start_world(("To Do", "new"), "—");
    check(&s);
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
}
