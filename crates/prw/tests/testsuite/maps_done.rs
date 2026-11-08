//! A delivered ticket's map says "Done" in words, as the diagram's boxes are keyed; the page ends it green on that word.
use crate::common;

use common::browser;
use common::chatworld::{get, serve_at};
use common::jiraworld::issue;
use common::server::Server;
use common::ticketworld::{check, jira_of, kept, sub, world, T0};
use common::PRW;
use testkit::Sandbox;

#[test]
fn a_done_tickets_map_and_a_done_subtasks_row_say_the_word_done() {
    let family = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("Done", "done"), "API-1"),
        sub("API-3", ("In Progress", "indeterminate"), "API-1"),
    ];
    let jira = jira_of(&family);
    let w = world(&jira);
    check(&w, T0);
    for (key, events) in [
        (
            "API-2",
            &[
                "plan",
                "written",
                "build_it",
                "test",
                "pr_opened",
                "merged",
                "delivered",
            ][..],
        ),
        ("API-3", &["plan"][..]),
    ] {
        for event in events {
            let by = if *event == "build_it" {
                "you"
            } else {
                "session:t"
            };
            let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
            assert_eq!(run.code, 0, "{key} {event}: {}", run.err);
        }
    }
    assert_eq!(kept(&w, "API-2")["state"], "done");
    let server = serve_at(&w, "t", T0);
    let story = get(&server, "/api/map?ticket=API-1");
    let ticket = get(&server, "/api/map?ticket=API-2");
    server.stop();
    assert_eq!(
        ticket["now"]["state"], "Done",
        "the ticket's map is {ticket}"
    );
    let one = |key: &str| {
        story["subtasks"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["key"] == key))
            .unwrap_or_else(|| panic!("no {key} in {story}"))
            .clone()
    };
    assert_eq!(one("API-2")["state"], "Done", "the story's map is {story}");
    assert_eq!(one("API-3")["state"], "Planning");
}

/// The gallery's two Stages fixtures, drawn by the page's own code: the ticket at Done and the story with a done subtask.
fn gallery(script: &str) -> Option<serde_json::Value> {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
    let server = Server::start(&s, &[]);
    let script = format!(
        "const fig = name => document.querySelector(`figure[data-state=\"${{name}}\"]`);\n{script}"
    );
    let got = browser::run(&server, "/gallery?only=mapticket", &script);
    server.stop();
    got
}

#[test]
fn the_page_ends_a_ticket_at_done_green_with_no_now_and_no_to_go() {
    let Some(got) = gallery(
        r#"const one = fig('a ticket at Done');
        return {line: one.querySelector('.sm-line').textContent,
          nowRow: one.querySelector('.sm-now').className, nowHead: [...one.querySelectorAll('h3.sm-h')].map(h => h.className),
          since: one.querySelector('.sm-now .sm-t').textContent, goRows: one.querySelectorAll('.sm-go .sm-row').length};"#,
    ) else {
        return;
    };
    assert_eq!(got["line"], "5 done · Done", "{got}");
    assert!(got["nowRow"].as_str().unwrap().contains("merged"), "{got}");
    assert!(got["nowHead"].to_string().contains("sm-h merged"), "{got}");
    assert_eq!(got["since"], "since 04:05");
    assert_eq!(got["goRows"], 0);
}

/// mapticket.js: a done subtask is a check, one whose session runs a blue dot, a started one with none an amber dot.
#[test]
fn mapticket_js_marks_a_done_subtask_with_a_check_and_a_started_one_with_a_dot() {
    let Some(got) = gallery(
        r#"const rows = [...fig('a story with three subtasks').querySelectorAll('.sm-go .sm-row')];
        return Object.fromEntries(rows.map(r => [r.querySelector('.sm-name').textContent.split(' · ')[0],
          r.querySelector('.sm-mark, .sm-dot, .sm-ring').className]));"#,
    ) else {
        return;
    };
    assert_eq!(got["API-217"], "sm-mark", "{got}");
    assert_eq!(got["API-213"], "sm-dot run", "{got}");
    assert_eq!(got["API-214"], "sm-dot waits", "{got}");
    assert_eq!(got["API-216"], "sm-ring", "{got}");
}

#[test]
fn a_subtask_jira_closed_that_never_had_a_step_reads_done_but_an_open_one_reads_not_started() {
    let family = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("In Progress", "indeterminate"), "API-1"),
        sub("API-3", ("Closed", "done"), "API-1"),
        sub("API-4", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&family);
    let w = world(&jira);
    check(&w, T0);
    let run = w.run(
        &[],
        "",
        &[
            "state",
            "move",
            "step",
            "API-2",
            "plan",
            "--by",
            "session:t",
        ],
    );
    assert_eq!(run.code, 0, "plan: {}", run.err);
    let server = serve_at(&w, "t", T0);
    let story = get(&server, "/api/map?ticket=API-1");
    server.stop();
    w.start(
        "plan",
        "plan",
        &[
            "--repo",
            "orders",
            "--ticket",
            "API-2",
            "--folder",
            w.folder("job").to_str().unwrap(),
        ],
    );
    let server = serve_at(&w, "t", T0);
    let alive = get(&server, "/api/map?ticket=API-1");
    server.stop();
    let running = |story: &serde_json::Value| {
        story["subtasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| {
                (
                    one["key"].as_str().unwrap().to_string(),
                    one["running"].clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert!(running(&story).iter().all(|(_, on)| on == false), "{story}");
    assert!(
        running(&alive).contains(&("API-2".to_string(), true.into())),
        "a live plan session on API-2 runs it: {alive}"
    );
    assert!(
        running(&alive).contains(&("API-3".to_string(), false.into())),
        "{alive}"
    );
    let one = |key: &str| {
        story["subtasks"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["key"] == key))
            .unwrap_or_else(|| panic!("no {key} in {story}"))
            .clone()
    };
    assert_eq!(one("API-2")["state"], "Planning", "{story}");
    assert_eq!(one("API-3")["state"], "Done", "{story}");
    assert_eq!(one("API-3")["label"], "Done", "{story}");
    assert!(
        one("API-3")["since"].is_null(),
        "no step, no since: {story}"
    );
    assert!(one("API-4")["state"].is_null(), "{story}");
    assert_eq!(one("API-4")["label"], "not started", "{story}");
}
