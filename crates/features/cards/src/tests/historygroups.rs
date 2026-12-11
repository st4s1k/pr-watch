use std::collections::HashSet;

use prw_types::clock;
use serde_json::{json, Value};

use super::HistoryGroups;
use crate::prlinks::Link;

fn pr_entry(repo: &str, number: u64, title: &str, state: &str, day: &str) -> Value {
    json!({
        "key": format!("{repo}#{number}"),
        "title": title,
        "state": state,
        "day": day,
        "url": format!("https://github.com/{repo}/pull/{number}"),
    })
}

fn link_row(pr: &str, ticket: &str, story: &str, sprint: &Value) -> Link {
    Link {
        pr: pr.into(),
        ticket: ticket.into(),
        story: story.into(),
        sprint: if sprint.is_null() {
            String::new()
        } else {
            sprint.to_string()
        },
    }
}

#[test]
fn sprints_go_active_first_then_newest_ended_then_no_sprint() {
    let now = clock::parse("2026-11-20T12:00:00Z").unwrap();
    let s23 =
        json!({"id": 23, "name": "Sprint 23", "state": "active", "end": "2026-11-25T00:00:00Z"});
    let s22 =
        json!({"id": 22, "name": "Sprint 22", "state": "closed", "end": "2026-11-11T00:00:00Z"});
    let s21 =
        json!({"id": 21, "name": "Sprint 21", "state": "closed", "end": "2026-10-28T00:00:00Z"});

    let found = json!({
        "at": {"github.com": "2026-11-20T12:00:00Z"},
        "prs": [
            pr_entry("acme/harbor", 1, "No sprint PR", "closed", "2026-11-18T10:00:00Z"),
            pr_entry("acme/harbor", 2, "Old sprint PR", "merged", "2026-10-27T10:00:00Z"),
            pr_entry("acme/harbor", 3, "Active sprint PR", "merged", "2026-11-16T10:00:00Z"),
            pr_entry("acme/harbor", 4, "Last sprint PR", "merged", "2026-11-05T10:00:00Z"),
        ]
    });
    let links = vec![
        link_row("acme/harbor#1", "", "", &Value::Null),
        link_row("acme/harbor#2", "KIT-100", "", &s21),
        link_row("acme/harbor#3", "KIT-151", "", &s23),
        link_row("acme/harbor#4", "KIT-132", "", &s22),
    ];
    let read = json!({
        "site": "https://jira.example",
        "rows": [
            {"key": "KIT-151", "title": "Round the quote", "url": "https://jira.example/browse/KIT-151", "subtask": false, "sprint": s23},
        ]
    });

    let grouped = HistoryGroups::of(&found, &links, Some(&read), &HashSet::new(), now);
    assert_eq!(grouped["searched"], true);
    assert_eq!(grouped["count"], 4);

    let sprints = grouped["sprints"].as_array().unwrap();
    let names: Vec<&str> = sprints
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Sprint 23", "Sprint 22", "Sprint 21", "No sprint"]);
    assert_eq!(sprints[0]["active"], true);
    assert_eq!(sprints[0]["when"], "ends Wed 25 Nov");
    assert_eq!(sprints[1]["active"], false);
    assert_eq!(sprints[1]["when"], "ended Wed 11 Nov");
    assert_eq!(sprints[3]["when"], "");
    assert_eq!(sprints[3]["prs"][0]["where"], "harbor #1");
    assert_eq!(sprints[3]["prs"][0]["day"], "18 Nov");
}

#[test]
fn a_subtask_sits_under_its_story_and_a_parentless_ticket_is_a_plain_row() {
    let now = clock::parse("2026-11-20T12:00:00Z").unwrap();
    let s23 =
        json!({"id": 23, "name": "Sprint 23", "state": "active", "end": "2026-11-25T00:00:00Z"});

    let found = json!({
        "at": {"github.com": "2026-11-20T12:00:00Z"},
        "prs": [
            pr_entry("acme/harbor", 214, "Add retry header", "merged", "2026-11-16T10:00:00Z"),
            pr_entry("acme/lantern", 58, "Round quote", "merged", "2026-11-13T10:00:00Z"),
        ]
    });
    let links = vec![
        link_row("acme/harbor#214", "KIT-143", "KIT-140", &s23),
        link_row("acme/lantern#58", "KIT-151", "", &s23),
    ];
    let read = json!({
        "site": "https://jira.example",
        "rows": [
            {"key": "KIT-140", "title": "Export job retries", "url": "https://jira.example/browse/KIT-140", "subtask": false, "sprint": s23},
            {"key": "KIT-143", "title": "Retry header on export calls", "url": "https://jira.example/browse/KIT-143", "subtask": true, "parent": {"key": "KIT-140", "title": "Export job retries"}, "sprint": s23},
            {"key": "KIT-151", "title": "Round the quote to cents", "url": "https://jira.example/browse/KIT-151", "subtask": false, "sprint": s23},
        ]
    });

    let grouped = HistoryGroups::of(&found, &links, Some(&read), &HashSet::new(), now);
    let sprint = &grouped["sprints"][0];
    assert_eq!(sprint["count"], 2);
    assert_eq!(sprint["stories"][0]["key"], "KIT-140");
    assert_eq!(sprint["stories"][0]["title"], "Export job retries");
    assert_eq!(sprint["stories"][0]["count"], 1);
    assert_eq!(sprint["stories"][0]["tickets"][0]["key"], "KIT-143");
    assert_eq!(
        sprint["stories"][0]["tickets"][0]["prs"][0]["where"],
        "harbor #214"
    );
    assert_eq!(sprint["tickets"][0]["key"], "KIT-151");
    assert_eq!(sprint["tickets"][0]["prs"][0]["where"], "lantern #58");
}

#[test]
fn a_pr_on_an_open_card_is_left_out() {
    let now = clock::parse("2026-11-20T12:00:00Z").unwrap();
    let s23 =
        json!({"id": 23, "name": "Sprint 23", "state": "active", "end": "2026-11-25T00:00:00Z"});

    let found = json!({
        "at": {"github.com": "2026-11-20T12:00:00Z"},
        "prs": [
            pr_entry("acme/harbor", 214, "Ended PR", "merged", "2026-11-16T10:00:00Z"),
            pr_entry("acme/harbor", 218, "Still open PR", "merged", "2026-11-17T10:00:00Z"),
        ]
    });
    let links = vec![
        link_row("acme/harbor#214", "KIT-143", "KIT-140", &s23),
        link_row("acme/harbor#218", "KIT-143", "KIT-140", &s23),
    ];
    let mut open = HashSet::new();
    open.insert("harbor#218".to_string());

    let grouped = HistoryGroups::of(&found, &links, None, &open, now);
    assert_eq!(grouped["count"], 1);
    assert_eq!(
        grouped["sprints"][0]["stories"][0]["tickets"][0]["prs"][0]["key"],
        "acme/harbor#214"
    );
}

#[test]
fn pr_with_no_ticket_goes_into_the_sprint_holding_its_merge_day() {
    let now = clock::parse("2026-12-02T12:00:00Z").unwrap();
    let s22 = json!({
        "id": 22,
        "name": "Sprint 22",
        "state": "closed",
        "start": "2026-11-04T09:00:00Z",
        "end": "2026-11-17T17:00:00Z"
    });
    let s23 = json!({
        "id": 23,
        "name": "Sprint 23",
        "state": "active",
        "start": "2026-11-18T09:00:00Z",
        "end": "2026-12-01T17:00:00Z"
    });
    let found = json!({
        "at": {"github.com": "2026-12-02T12:00:00Z"},
        "prs": [
            pr_entry("acme/harbor", 10, "Unticketed fix", "merged", "2026-11-12T14:00:00Z"),
        ]
    });
    let links = vec![link_row("acme/harbor#10", "", "", &Value::Null)];
    let read = json!({
        "site": "https://jira.example",
        "rows": [
            {"key": "KIT-1", "title": "A", "url": "https://jira.example/browse/KIT-1", "subtask": false, "sprint": s23, "past": s22},
        ]
    });

    let grouped = HistoryGroups::of(&found, &links, Some(&read), &HashSet::new(), now);
    let sprints = grouped["sprints"].as_array().unwrap();
    assert_eq!(sprints.len(), 1);
    assert_eq!(sprints[0]["name"], "Sprint 22");
    assert_eq!(sprints[0]["prs"][0]["key"], "acme/harbor#10");
}

#[test]
fn ticket_with_no_sprint_uses_merge_day_and_touching_start_day_picks_later_sprint() {
    let now = clock::parse("2026-12-02T12:00:00Z").unwrap();
    let s22 = json!({
        "id": 22,
        "name": "Sprint 22",
        "state": "closed",
        "start": "2026-11-04T09:00:00Z",
        "end": "2026-11-18T09:00:00Z"
    });
    let s23 = json!({
        "id": 23,
        "name": "Sprint 23",
        "state": "active",
        "start": "2026-11-18T10:00:00Z",
        "end": "2026-12-01T17:00:00Z"
    });
    let found = json!({
        "at": {"github.com": "2026-12-02T12:00:00Z"},
        "prs": [
            pr_entry("acme/harbor", 20, "Mid sprint", "merged", "2026-11-12T10:00:00Z"),
            pr_entry("acme/harbor", 21, "Start day", "merged", "2026-11-18T08:00:00Z"),
        ]
    });
    let links = vec![
        link_row("acme/harbor#20", "KIT-200", "", &Value::Null),
        Link {
            pr: "acme/harbor#21".into(),
            ticket: "KIT-201".into(),
            story: String::new(),
            sprint: "none".into(),
        },
    ];
    let read = json!({
        "site": "https://jira.example",
        "rows": [
            {"key": "KIT-1", "title": "A", "url": "https://jira.example/browse/KIT-1", "subtask": false, "sprint": s23, "past": s22},
        ]
    });

    let grouped = HistoryGroups::of(&found, &links, Some(&read), &HashSet::new(), now);
    let sprints = grouped["sprints"].as_array().unwrap();
    assert_eq!(sprints.len(), 2);
    assert_eq!(sprints[0]["name"], "Sprint 23");
    assert_eq!(sprints[0]["tickets"][0]["key"], "KIT-201");
    assert_eq!(sprints[1]["name"], "Sprint 22");
    assert_eq!(sprints[1]["tickets"][0]["key"], "KIT-200");
}

#[test]
fn merge_day_outside_every_sprint_stays_in_no_sprint() {
    let now = clock::parse("2026-12-10T12:00:00Z").unwrap();
    let s22 = json!({
        "id": 22,
        "name": "Sprint 22",
        "state": "closed",
        "start": "2026-11-04T09:00:00Z",
        "end": "2026-11-17T17:00:00Z"
    });
    let found = json!({
        "at": {"github.com": "2026-12-10T12:00:00Z"},
        "prs": [
            pr_entry("acme/harbor", 30, "Too early", "merged", "2026-10-15T10:00:00Z"),
            pr_entry("acme/harbor", 31, "Too late", "merged", "2026-12-05T10:00:00Z"),
        ]
    });
    let links = vec![
        link_row("acme/harbor#30", "", "", &Value::Null),
        link_row("acme/harbor#31", "", "", &Value::Null),
    ];
    let read = json!({
        "site": "https://jira.example",
        "rows": [
            {"key": "KIT-1", "title": "A", "url": "https://jira.example/browse/KIT-1", "subtask": false, "past": s22},
        ]
    });

    let grouped = HistoryGroups::of(&found, &links, Some(&read), &HashSet::new(), now);
    let sprints = grouped["sprints"].as_array().unwrap();
    assert_eq!(sprints.len(), 1);
    assert_eq!(sprints[0]["name"], "No sprint");
    assert_eq!(sprints[0]["count"], 2);
}

#[test]
fn pr_with_a_ticket_sprint_keeps_it_even_when_merged_in_another_sprint() {
    let now = clock::parse("2026-12-02T12:00:00Z").unwrap();
    let s22 = json!({
        "id": 22,
        "name": "Sprint 22",
        "state": "closed",
        "start": "2026-11-04T09:00:00Z",
        "end": "2026-11-17T17:00:00Z"
    });
    let s23 = json!({
        "id": 23,
        "name": "Sprint 23",
        "state": "active",
        "start": "2026-11-18T09:00:00Z",
        "end": "2026-12-01T17:00:00Z"
    });
    let found = json!({
        "at": {"github.com": "2026-12-02T12:00:00Z"},
        "prs": [
            pr_entry("acme/harbor", 40, "Late merge", "merged", "2026-11-19T10:00:00Z"),
        ]
    });
    let links = vec![link_row("acme/harbor#40", "KIT-40", "", &s22)];
    let read = json!({
        "site": "https://jira.example",
        "rows": [
            {"key": "KIT-1", "title": "A", "url": "https://jira.example/browse/KIT-1", "subtask": false, "sprint": s23, "past": s22},
        ]
    });

    let grouped = HistoryGroups::of(&found, &links, Some(&read), &HashSet::new(), now);
    let sprints = grouped["sprints"].as_array().unwrap();
    assert_eq!(sprints.len(), 1);
    assert_eq!(sprints[0]["name"], "Sprint 22");
    assert_eq!(sprints[0]["tickets"][0]["key"], "KIT-40");
}
