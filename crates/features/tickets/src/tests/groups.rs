use std::collections::{HashMap, HashSet};

use prw_answers::tickets::{TicketGroup, TicketRow};
use serde_json::json;

use super::{Groups, Unit};
use crate::statusfolds::Folds;
use crate::typed::Typed;

#[test]
fn place_classifies_sprint_and_progress_states() {
    let cases = [
        (
            "active sprint",
            json!({"category": "new", "sprint": {"id": 10, "state": "active"}}),
            false,
            "active",
        ),
        (
            "done with past sprint",
            json!({"category": "done", "past": {"id": 9, "state": "closed"}}),
            false,
            "past",
        ),
        (
            "done without sprint",
            json!({"category": "done"}),
            false,
            "done",
        ),
        (
            "started outside sprint",
            json!({"category": "indeterminate"}),
            true,
            "started",
        ),
        (
            "future sprint",
            json!({"category": "new", "sprint": {"id": 11, "state": "future"}}),
            false,
            "future",
        ),
        ("backlog", json!({"category": "new"}), false, "backlog"),
    ];

    for (name, row, began, want_kind) in cases {
        let (kind, sprint) = Groups::place(&row, began);
        assert_eq!(kind, want_kind, "{name}");
        assert_eq!(
            sprint.is_some(),
            matches!(want_kind, "active" | "past" | "future"),
            "{name}"
        );
    }
}

#[test]
fn build_handles_flat_and_sprint_modes_with_waiting_and_older_sprints() {
    let rows = [
        json!({"key": "T-1", "status": "In Progress", "category": "indeterminate", "mine": true,
            "sprint": {"id": 20, "name": "Sprint 20", "state": "active"}}),
        json!({"key": "T-2", "status": "To Do", "category": "new", "mine": true,
            "sprint": {"id": 21, "name": "Sprint 21", "state": "future"}}),
        json!({"key": "T-3", "status": "Done", "category": "done", "mine": true,
            "past": {"id": 19, "name": "Sprint 19", "state": "closed", "end": "2026-10-10T12:00:00Z"}}),
        json!({"key": "T-4", "status": "Done", "category": "done", "mine": true,
            "past": {"id": 18, "name": "Sprint 18", "state": "closed", "end": "2026-10-03T12:00:00Z"}}),
        json!({"key": "T-5", "status": "In Progress", "category": "indeterminate", "mine": true}),
        json!({"key": "T-6", "status": "To Do", "category": "new", "mine": true}),
        json!({"key": "T-7", "status": "Done", "category": "done", "mine": true}),
    ];
    let units: Vec<Unit> = rows
        .iter()
        .map(|head| Unit {
            head,
            subtasks: vec![],
        })
        .collect();
    let lines: HashMap<String, TicketRow> = rows
        .iter()
        .map(|r| {
            let key = r["key"].as_str().unwrap();
            let tone = if key == "T-1" { "you" } else { "run" };
            (
                key.to_string(),
                Typed::of(json!({"key": key, "now": {"tone": tone, "text": "status"}})),
            )
        })
        .collect();

    let began = HashSet::from(["T-1", "T-5"]);

    let sprint_out = Groups::build(
        &units,
        lines.clone(),
        &began,
        &json!({"sprints": true}),
        &Folds::none(),
    );
    let sprint_ids: Vec<&str> = sprint_out.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(
        sprint_ids,
        [
            "waiting",
            "started",
            "future:21",
            "backlog",
            "past:19",
            "older-sprints",
            "done"
        ]
    );
    assert_eq!(Groups::waiting(&sprint_out), 1);

    let flat_out = Groups::build(
        &units,
        lines,
        &began,
        &json!({"sprints": false}),
        &Folds::none(),
    );
    let flat_ids: Vec<&str> = flat_out.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(flat_ids, ["waiting", "open", "done"]);
    assert_eq!(Groups::waiting(&flat_out), 1);

    let empty = Groups::build(
        &[],
        HashMap::new(),
        &began,
        &json!({"sprints": true}),
        &Folds::none(),
    );
    assert_eq!(empty, Vec::<TicketGroup>::new());
}

#[test]
fn closed_ticket_never_lands_in_waiting_for_you() {
    let head = json!({"key": "T-1", "status": "Done", "category": "done", "mine": true});
    let units = [Unit {
        head: &head,
        subtasks: vec![],
    }];
    let lines: HashMap<String, TicketRow> = [(
        "T-1".to_string(),
        Typed::of(json!({"key": "T-1", "now": {"tone": "you", "text": "your own task"}})),
    )]
    .into();
    let shown = Groups::build(
        &units,
        lines,
        &HashSet::new(),
        &json!({"sprints": false}),
        &Folds::none(),
    );
    let ids: Vec<&str> = shown.iter().map(|group| group.id.as_str()).collect();
    assert_eq!(ids, ["done"]);
    assert_eq!(Groups::waiting(&shown), 0);
}

#[test]
fn a_jira_blocked_subtask_never_lifts_its_owner_line_onto_the_story() {
    let story = json!({"key": "T-1", "category": "indeterminate", "mine": true});
    let subtask = |blocked: bool| {
        let mut row = json!({"key": "T-2", "category": "indeterminate", "mine": true, "parent": {"key": "T-1"}});
        if blocked {
            row["blockedBy"] = json!([{"key": "T-9", "word": "is blocked by", "status": "To Do"}]);
        }
        row
    };
    let lifted = |blocked: bool| {
        let sub = subtask(blocked);
        let units = [Unit {
            head: &story,
            subtasks: vec![&sub],
        }];
        let mut lines: HashMap<String, TicketRow> = [
            ("T-1".to_string(), Typed::of(json!({"key": "T-1"}))),
            (
                "T-2".to_string(),
                Typed::of(json!({"key": "T-2", "now": {"tone": "you", "text": "your own task"}})),
            ),
        ]
        .into();
        Groups::lift_owner(&units, &mut lines);
        lines["T-1"].now.is_some()
    };
    assert!(lifted(false));
    assert!(!lifted(true));
}

#[test]
fn a_jira_blocked_status_or_flagged_subtask_never_lifts_onto_the_story() {
    let story = json!({"key": "T-1", "category": "indeterminate", "mine": true});
    let lifted = |sub: serde_json::Value| {
        let units = [Unit {
            head: &story,
            subtasks: vec![&sub],
        }];
        let mut lines: HashMap<String, TicketRow> = [
            ("T-1".to_string(), Typed::of(json!({"key": "T-1"}))),
            (
                "T-2".to_string(),
                Typed::of(json!({"key": "T-2", "now": {"tone": "you", "text": "your own task"}})),
            ),
        ]
        .into();
        Groups::lift_owner(&units, &mut lines);
        lines["T-1"].now.is_some()
    };

    assert!(!lifted(json!({
        "key": "T-2",
        "status": "Blocked",
        "category": "indeterminate",
        "mine": true,
        "parent": {"key": "T-1"}
    })));
    assert!(!lifted(json!({
        "key": "T-2",
        "status": "In Progress",
        "flagged": true,
        "category": "indeterminate",
        "mine": true,
        "parent": {"key": "T-1"}
    })));
}

fn lines_of(keys: &[&str]) -> HashMap<String, TicketRow> {
    keys.iter()
        .map(|key| (key.to_string(), Typed::of(json!({"key": key}))))
        .collect()
}

#[derive(Debug, PartialEq)]
struct Drawn {
    group: String,
    count: String,
    keys: Vec<String>,
}

impl Drawn {
    fn new(group: &str, count: &str, keys: &[&str]) -> Self {
        Self {
            group: group.to_string(),
            count: count.to_string(),
            keys: keys.iter().map(ToString::to_string).collect(),
        }
    }

    fn all_in(groups: &[TicketGroup]) -> Vec<Self> {
        groups
            .iter()
            .flat_map(|group| {
                let keys: Vec<&str> = group.rows.iter().map(|row| row.key.as_str()).collect();
                std::iter::once(Self::new(&group.id, &group.count, &keys))
                    .chain(Self::all_in(&group.sprints))
            })
            .collect()
    }
}

#[test]
fn a_ticket_listed_twice_is_drawn_and_counted_once() {
    let sprint = json!({"id": 20, "name": "Sprint 20", "state": "active"});
    let first = json!({"key": "T-1", "status": "To Do", "category": "new", "mine": true,
        "sprint": sprint});
    let moved = json!({"key": "T-1", "status": "Done", "category": "done", "mine": true,
        "sprint": sprint});
    for again in [&first, &moved] {
        let units = [&first, again].map(|head| Unit {
            head,
            subtasks: vec![],
        });
        let build = |read| {
            Groups::build(
                &units,
                lines_of(&["T-1"]),
                &HashSet::new(),
                &read,
                &Folds::none(),
            )
        };

        assert_eq!(
            Drawn::all_in(&build(json!({"sprints": true}))),
            [
                Drawn::new("active:20", "1", &[]),
                Drawn::new("status:20:to do", "1", &["T-1"])
            ]
        );
        assert_eq!(
            Drawn::all_in(&build(json!({"sprints": false}))),
            [Drawn::new("open", "", &["T-1"])]
        );
    }
}

#[test]
fn a_subtask_listed_twice_is_drawn_and_counted_once_under_its_story() {
    let story = json!({"key": "T-1", "status": "To Do", "category": "new", "mine": true});
    let subtask = json!({"key": "T-2", "status": "To Do", "category": "new", "mine": true});
    let units = [Unit {
        head: &story,
        subtasks: vec![&subtask, &subtask],
    }];

    let shown = Groups::build(
        &units,
        lines_of(&["T-1", "T-2"]),
        &HashSet::new(),
        &json!({"sprints": true}),
        &Folds::none(),
    );

    assert_eq!(
        Drawn::all_in(&shown),
        [Drawn::new("backlog", "2", &["T-1"])]
    );
    let subtasks: Vec<&str> = shown[0].rows[0]
        .subtasks
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    assert_eq!(subtasks, ["T-2"]);
}

#[test]
fn status_group_hides_story_status_but_keeps_subtask_status_badges() {
    let sprint = json!({"id": 20, "name": "Sprint 20", "state": "active"});
    let story = json!({"key": "T-1", "status": "Pending", "category": "new", "mine": true,
        "sprint": sprint});
    let same = json!({"key": "T-2", "status": "Pending", "category": "new", "mine": true,
        "parent": {"key": "T-1"}});
    let other = json!({"key": "T-3", "status": "Blocked", "category": "indeterminate", "mine": true,
        "parent": {"key": "T-1"}});
    let units = [Unit {
        head: &story,
        subtasks: vec![&same, &other],
    }];
    let lines: HashMap<String, TicketRow> = [
        (
            "T-1".to_string(),
            Typed::of(json!({"key": "T-1", "status": "Pending"})),
        ),
        (
            "T-2".to_string(),
            Typed::of(json!({"key": "T-2", "status": "Pending"})),
        ),
        (
            "T-3".to_string(),
            Typed::of(json!({"key": "T-3", "status": "Blocked"})),
        ),
    ]
    .into();

    let shown = Groups::build(
        &units,
        lines,
        &HashSet::new(),
        &json!({"sprints": true}),
        &Folds::none(),
    );

    let pending = shown[0]
        .sprints
        .iter()
        .find(|group| group.id == "status:20:pending")
        .expect("pending status group");
    let row = &pending.rows[0];
    assert!(row.quiet.status);
    assert_eq!(row.subtasks.len(), 2);
    assert!(!row.subtasks[0].quiet.status);
    assert!(!row.subtasks[1].quiet.status);
}
