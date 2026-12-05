use mockall::predicate::eq;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, memory, paragraph};
use crate::qa::Qa;
use crate::MockTracker;

fn tracker(body: Value) -> MockTracker {
    let mut tracker = MockTracker::new();
    tracker
        .expect_status_comment()
        .returning(move |_| Ok(Some(json!({"id": "77", "body": body.clone()}))));
    tracker
        .expect_site()
        .returning(|| "https://jira.test".into());
    tracker
}

fn status(note: &str) -> Value {
    doc(&[
        heading("Status"),
        paragraph("built"),
        heading("For QA"),
        paragraph(note),
    ])
}

#[test]
fn a_by_hand_check_goes_under_for_qa_with_the_subtask_key() {
    let mut tracker = tracker(status("Open the page."));
    let sent = doc(&[
        heading("Status"),
        paragraph("built"),
        heading("For QA"),
        paragraph("Open the page."),
        paragraph("By hand (API-1): run the nightly job"),
    ]);
    tracker
        .expect_edit_comment()
        .with(eq("API-9"), eq("77"), eq(json!({"body": sent})))
        .times(1)
        .returning(|_, _, _| Ok(json!({})));
    ByHand {
        tracker: &tracker,
        conn: &memory(),
    }
    .carry("API-9", "API-1", "run the nightly job")
    .unwrap();
}

#[test]
fn a_story_with_no_status_comment_carries_nothing_and_fails_not() {
    let mut tracker = MockTracker::new();
    tracker.expect_status_comment().returning(|_| Ok(None));
    tracker.expect_edit_comment().times(0);
    ByHand {
        tracker: &tracker,
        conn: &memory(),
    }
    .carry("API-9", "API-1", "run the nightly job")
    .unwrap();
}

#[test]
fn the_same_check_is_added_once() {
    let mut tracker = tracker(doc(&[
        heading("For QA"),
        paragraph("By hand (API-1): run the nightly job"),
    ]));
    let again = doc(&[
        heading("For QA"),
        paragraph("By hand (API-1): run the nightly job"),
    ]);
    tracker
        .expect_edit_comment()
        .with(eq("API-9"), eq("77"), eq(json!({"body": again})))
        .times(1)
        .returning(|_, _, _| Ok(json!({})));
    ByHand {
        tracker: &tracker,
        conn: &memory(),
    }
    .carry("API-9", "API-1", "run the nightly job")
    .unwrap();
}

#[test]
fn the_qa_note_keeps_the_by_hand_checks_of_earlier_subtasks() {
    let before = doc(&[
        heading("For QA"),
        paragraph("No: not yet"),
        paragraph("By hand (API-1): run the nightly job"),
    ]);
    let after = Qa::with_note(&before, vec![paragraph("Open the page.")]);
    assert_eq!(
        after,
        vec![
            heading("For QA"),
            paragraph("Open the page."),
            paragraph("By hand (API-1): run the nightly job"),
        ]
    );
}
