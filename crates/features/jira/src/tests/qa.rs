use mockall::predicate::eq;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, memory, paragraph};
use crate::MockTracker;

fn tracker() -> MockTracker {
    let mut tracker = MockTracker::new();
    tracker.expect_status_comment().returning(|_| {
        Ok(Some(json!({"id": "77", "body": doc(&[
            heading("Status"), paragraph("built"), heading("For QA"), paragraph("No: not yet"),
        ])})))
    });
    tracker
        .expect_site()
        .returning(|| "https://jira.test".into());
    tracker
}

fn written(tracker: &MockTracker, note: &str) -> Reply {
    let conn = memory();
    Qa {
        tracker,
        conn: &conn,
        key: "PRJ-1",
        dry_run: false,
    }
    .write(adf::to_adf(note))
}

#[test]
fn the_qa_note_replaces_only_the_for_qa_part() {
    let mut tracker = tracker();
    let sent = doc(&[
        heading("Status"),
        paragraph("built"),
        heading("For QA"),
        paragraph("Open the page."),
    ]);
    tracker
        .expect_edit_comment()
        .with(eq("PRJ-1"), eq("77"), eq(json!({"body": sent})))
        .times(1)
        .returning(|_, _, _| Ok(json!({})));
    written(&tracker, "Open the page.\n").unwrap();
}

#[test]
fn the_qa_note_names_a_person_with_a_mention_and_a_wrong_name_edits_nothing() {
    let mut tracker = tracker();
    tracker
        .expect_people()
        .returning(|_| Ok(json!([{"accountId": "a-1", "displayName": "AnnLee"}])));
    let refused = written(&tracker, "Ask @Ann Lee.\n").unwrap_err();
    assert!(refused.line.contains("AnnLee"), "{}", refused.line);
    tracker
        .expect_edit_comment()
        .withf(|_, _, body| {
            body["body"]["content"][3]["content"][1]
                == json!({"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}})
        })
        .times(1)
        .returning(|_, _, _| Ok(json!({})));
    written(&tracker, "Ask @AnnLee for the test user.\n").unwrap();
}
