use mockall::predicate::eq;
use prw_core::keep;
use serde_json::json;

use super::*;
use crate::docs::{comment, doc, kept, memory, paragraph};
use crate::MockTracker;

fn tracker(story: &'static str) -> MockTracker {
    let mut tracker = MockTracker::new();
    tracker
        .expect_status_comment()
        .with(eq(story))
        .returning(|_| Ok(Some(comment("91", &[paragraph("old")]))));
    tracker
        .expect_site()
        .returning(|| "https://jira.test".into());
    tracker
}

#[test]
fn the_status_comment_is_edited_once_and_kept_as_pr_watchs_own() {
    let mut tracker = tracker("PRJ-1");
    tracker
        .expect_edit_comment()
        .with(
            eq("PRJ-1"),
            eq("91"),
            eq(json!({"body": doc(&[paragraph("new")])})),
        )
        .times(1)
        .returning(|_, _, _| Ok(json!({})));
    let conn = memory();
    let status = Status {
        tracker: &tracker,
        conn: &conn,
        dry_run: false,
    };
    let said = status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap();
    assert_eq!(
        said,
        "200 91 https://jira.test/browse/PRJ-1?focusedCommentId=91\n"
    );
    assert_eq!(kept(&conn), ["PRJ-1 91"]);
}

#[test]
fn a_subtask_edits_its_story_and_a_task_under_an_epic_its_own() {
    let conn = memory();
    let rows = json!({"rows": [
        {"key": "PRJ-2", "subtask": true, "parent": {"key": "PRJ-1"}},
        {"key": "PRJ-6", "subtask": false, "parent": {"key": "PRJ-4"}},
    ], "family": []});
    keep::Keep::on(&conn)
        .serve_put("tickets-read", &rows.to_string())
        .unwrap();
    for (key, story) in [("PRJ-2", "PRJ-1"), ("PRJ-6", "PRJ-6")] {
        let mut tracker = tracker(story);
        tracker
            .expect_edit_comment()
            .times(1)
            .returning(|_, _, _| Ok(json!({})));
        let status = Status {
            tracker: &tracker,
            conn: &conn,
            dry_run: false,
        };
        status.edit(key, |_| Ok(vec![paragraph("new")])).unwrap();
    }
}

#[test]
fn a_dry_run_shows_the_document_and_sends_nothing() {
    let tracker = tracker("PRJ-1");
    let conn = memory();
    let status = Status {
        tracker: &tracker,
        conn: &conn,
        dry_run: true,
    };
    let said = status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&said).unwrap(),
        doc(&[paragraph("new")])
    );
    assert_eq!(kept(&conn), Vec::<String>::new());
}

#[test]
fn a_story_with_no_status_comment_refuses_and_sends_nothing() {
    let mut tracker = MockTracker::new();
    tracker.expect_status_comment().returning(|_| Ok(None));
    let conn = memory();
    let status = Status {
        tracker: &tracker,
        conn: &conn,
        dry_run: false,
    };
    let refused = status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap_err();
    assert_eq!(refused.code, 1);
    assert!(refused.line.contains("status comment"), "{}", refused.line);
}
