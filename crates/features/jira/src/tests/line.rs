use mockall::predicate::eq;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, memory, paragraph};
use crate::MockTracker;

fn item(said: &str) -> Value {
    json!({"type": "listItem", "content": [paragraph(said)]})
}

fn status(waiting: Value) -> Vec<Value> {
    vec![
        heading("Status"),
        heading("Waiting on"),
        waiting,
        paragraph("Twice: same words here"),
        paragraph("Twice: same words there"),
        heading("Not changed"),
        paragraph("A rejected single does not yet return maxAllowedStake."),
    ]
}

fn list(items: &[&str]) -> Value {
    let items: Vec<Value> = items.iter().map(|said| item(said)).collect();
    json!({"type": "bulletList", "content": items})
}

const FIRST: &str = "A rejected single does not yet return maxAllowedStake.";
const SECOND: &str = "A review of billing #12.";

fn tracker(nodes: Vec<Value>, sent: Option<Vec<Value>>) -> MockTracker {
    let mut tracker = MockTracker::new();
    tracker
        .expect_status_comment()
        .returning(move |_| Ok(Some(json!({"id": "63", "body": doc(&nodes)}))));
    tracker
        .expect_site()
        .returning(|| "https://jira.test".into());
    if let Some(sent) = sent {
        tracker
            .expect_edit_comment()
            .with(eq("PRJ-1"), eq("63"), eq(json!({"body": doc(&sent)})))
            .times(1)
            .returning(|_, _, _| Ok(json!({})));
    }
    tracker
}

fn edited(tracker: &MockTracker, section: &str, old: &str, new: Option<&str>) -> Reply {
    let conn = memory();
    let line = Line {
        tracker,
        conn: &conn,
        key: "PRJ-1",
        section,
        old,
        dry_run: false,
    };
    match new {
        Some(new) => line.replace(new),
        None => line.remove(),
    }
}

#[test]
fn the_one_line_that_holds_the_words_is_replaced_and_the_rest_stays() {
    let tracker = tracker(
        status(list(&[FIRST, SECOND])),
        Some(status(list(&["Orders #237 adds it.", SECOND]))),
    );
    edited(
        &tracker,
        "Waiting on",
        "does not yet return  maxAllowedStake",
        Some("Orders #237 adds it.\n"),
    )
    .unwrap();
}

#[test]
fn a_replace_or_a_remove_with_no_or_two_matches_refuses_and_sends_nothing() {
    let tracker = tracker(status(list(&[FIRST, SECOND])), None);
    for new in [Some("x\n"), None] {
        let none = edited(&tracker, "Waiting on", "never written", new).unwrap_err();
        assert!(
            none.line.contains("No line under Waiting on holds"),
            "{}",
            none.line
        );
        let two = edited(&tracker, "Waiting on", "same words", new).unwrap_err();
        assert!(
            two.line.contains("2 lines under Waiting on hold"),
            "{}",
            two.line
        );
        assert!(two.line.contains("Give more of the line."), "{}", two.line);
    }
}

#[test]
fn remove_takes_one_list_item_and_leaves_the_rest() {
    let tracker = tracker(status(list(&[FIRST, SECOND])), Some(status(list(&[FIRST]))));
    edited(&tracker, "Waiting on", "review of billing", None).unwrap();
}

#[test]
fn removing_the_last_item_of_a_section_leaves_nothing_and_no_empty_list() {
    let nodes = vec![
        heading("Status"),
        heading("Waiting on"),
        list(&["Only one."]),
        heading("Not changed"),
        paragraph("Same."),
    ];
    let mut sent = nodes.clone();
    sent[2] = paragraph("Nothing.");
    let tracker = tracker(nodes, Some(sent));
    edited(&tracker, "Waiting on", "Only one", None).unwrap();
}

#[test]
fn remove_takes_a_paragraph_line() {
    let before = status(list(&[FIRST, SECOND]));
    let mut sent = before.clone();
    sent.pop();
    sent.push(paragraph("Nothing."));
    let tracker = tracker(before, Some(sent));
    edited(&tracker, "Not changed", "does not yet return", None).unwrap();
}

#[test]
fn remove_under_a_missing_heading_refuses() {
    let tracker = tracker(status(list(&[FIRST])), None);
    let refused = edited(&tracker, "Nowhere", "x", None).unwrap_err();
    assert!(
        refused.line.contains("no Nowhere heading"),
        "{}",
        refused.line
    );
}
