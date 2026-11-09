//! A delivered ticket's map says "Done" in words, as the diagram's boxes are keyed.
use crate::common;

use common::chatworld::{get, serve_at};
use common::jiraworld::issue;
use common::ticketworld::{check, jira_of, kept, sub, world, T0};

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
