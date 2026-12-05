use std::fs;

use mockall::predicate::eq;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, kept, paragraph};
use crate::MockTracker;

fn state() -> (StateDir, std::path::PathBuf) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("prw-comment-{}-{next}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    (StateDir::new(&dir), dir)
}

fn tracker(there: Vec<Value>) -> MockTracker {
    let mut tracker = MockTracker::new();
    tracker
        .expect_site()
        .returning(|| "https://jira.test".into());
    tracker
        .expect_myself()
        .returning(|| Ok(json!({"accountId": "me-id"})));
    tracker
        .expect_comments()
        .returning(move |_| Ok(there.clone()));
    tracker
}

fn comment<'a>(tracker: &'a MockTracker, state_dir: &'a StateDir) -> Comment<'a> {
    Comment {
        tracker,
        state_dir,
        key: "PRJ-1",
        update: None,
        reply_to: None,
        dry_run: false,
    }
}

fn mine(id: &str, said: &str) -> Value {
    json!({"id": id, "author": {"accountId": "me-id"}, "body": doc(&[paragraph(said)])})
}

#[test]
fn a_comment_is_posted_once_with_its_words_and_kept_as_pr_watchs_own() {
    let mut tracker = tracker(vec![
        json!({"id": "5", "author": {"accountId": "other-id"}, "body": doc(&[paragraph("A note")])}),
        mine("6", "Other words"),
    ]);
    tracker
        .expect_comment()
        .with(
            eq("PRJ-1"),
            eq(json!({"body": doc(&[paragraph("A note")])})),
        )
        .times(1)
        .returning(|_, _| Ok(json!({"id": "77"})));
    let (state_dir, dir) = state();
    let said = comment(&tracker, &state_dir)
        .send(doc(&[paragraph("A note")]))
        .unwrap();
    assert_eq!(
        said,
        "200 77 https://jira.test/browse/PRJ-1?focusedCommentId=77\n"
    );
    assert_eq!(kept(&store::open(&state_dir.db()).unwrap()), ["PRJ-1 77"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_comment_posted_already_is_not_posted_again() {
    let tracker = tracker(vec![mine("77", "A note")]);
    let (state_dir, _) = state();
    let said = comment(&tracker, &state_dir)
        .send(doc(&[paragraph("A note")]))
        .unwrap();
    assert!(said.starts_with("Already there 77 "), "{said}");
}

#[test]
fn a_comment_with_a_mention_posted_already_is_not_posted_again() {
    let there = doc(&[json!({"type": "paragraph", "content": [
        {"type": "text", "text": "Ask "},
        {"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}}]})]);
    let mut tracker = tracker(vec![
        json!({"id": "77", "author": {"accountId": "me-id"}, "body": there}),
    ]);
    tracker
        .expect_people()
        .returning(|_| Ok(json!([{"accountId": "a-1", "displayName": "AnnLee"}])));
    let (state_dir, _) = state();
    let said = comment(&tracker, &state_dir)
        .send(doc(&[paragraph("Ask @AnnLee")]))
        .unwrap();
    assert!(said.starts_with("Already there 77 "), "{said}");
}

#[test]
fn an_edit_changes_the_comment_in_place_and_asks_nothing_first() {
    let mut tracker = MockTracker::new();
    tracker
        .expect_comment_by_id()
        .returning(|_, _| Ok(json!({"id": "77", "body": doc(&[paragraph("old")])})));
    tracker
        .expect_site()
        .returning(|| "https://jira.test".into());
    tracker
        .expect_edit_comment()
        .with(
            eq("PRJ-1"),
            eq("77"),
            eq(json!({"body": doc(&[paragraph("A note")])})),
        )
        .times(1)
        .returning(|_, _, _| Ok(json!({})));
    let (state_dir, _) = state();
    let mut edit = comment(&tracker, &state_dir);
    edit.update = Some("77");
    let said = edit.send(doc(&[paragraph("A note")])).unwrap();
    assert!(said.starts_with("200 77 "), "{said}");
}

#[test]
fn a_reply_goes_into_the_thread_of_the_comment_it_answers() {
    let mut tracker = tracker(Vec::new());
    tracker
        .expect_comment_by_id()
        .with(eq("PRJ-1"), eq("77"))
        .returning(|_, _| Ok(json!({"id": "77", "parentId": "70"})));
    tracker
        .expect_comment()
        .with(
            eq("PRJ-1"),
            eq(json!({"body": doc(&[paragraph("A note")]), "parentId": 70})),
        )
        .times(1)
        .returning(|_, _| Ok(json!({"id": "78", "parentId": "70"})));
    let (state_dir, _) = state();
    let mut reply = comment(&tracker, &state_dir);
    reply.reply_to = Some("77");
    let said = reply.send(doc(&[paragraph("A note")])).unwrap();
    assert!(said.trim_end().ends_with(" in thread 70"), "{said}");
}

#[test]
fn a_dry_run_shows_the_mention_part_and_writes_nothing() {
    let mut tracker = MockTracker::new();
    tracker
        .expect_people()
        .returning(|_| Ok(json!([{"accountId": "a-1", "displayName": "AnnLee"}])));
    let (state_dir, _) = state();
    let mut dry = comment(&tracker, &state_dir);
    dry.dry_run = true;
    let shown = dry.send(doc(&[paragraph("Ask @AnnLee")])).unwrap();
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown["type"], "doc", "the bare document, as with no name");
    assert_eq!(shown["content"][0]["content"][1]["attrs"]["id"], "a-1");
}

#[test]
fn a_name_jira_does_not_know_posts_nothing() {
    let mut tracker = MockTracker::new();
    tracker.expect_people().returning(|_| Ok(json!([])));
    let (state_dir, _) = state();
    let refused = comment(&tracker, &state_dir)
        .send(doc(&[paragraph("Ask @Zed")]))
        .unwrap_err();
    assert!(refused.line.contains("'@Zed'"), "{}", refused.line);
}

#[test]
fn a_first_post_says_not_yet_under_for_qa_and_an_edit_keeps_the_sessions_words() {
    let markdown = "#### Status\n\nbuilt\n\n#### For QA\n\nNo: nothing until deploy\n";
    let first = adf::plain(&Comment::draft(markdown, None, true));
    assert!(first.contains("No: not yet"), "{first}");
    assert!(!first.contains("until deploy"), "{first}");
    let edit = adf::plain(&Comment::draft(markdown, None, false));
    assert!(edit.contains("No: nothing until deploy"), "{edit}");
}

#[test]
fn an_edit_keeps_the_by_hand_lines_the_comment_already_has_under_for_qa() {
    let mut tracker = MockTracker::new();
    tracker
        .expect_site()
        .returning(|| "https://jira.test".into());
    tracker.expect_comment_by_id().returning(|_, _| {
        Ok(json!({"id": "77", "body": doc(&[
            heading("For QA"),
            paragraph("By hand (PRJ-2): run the nightly job"),
        ])}))
    });
    let sent = doc(&[
        heading("For QA"),
        paragraph("Open the page."),
        paragraph("By hand (PRJ-2): run the nightly job"),
    ]);
    tracker
        .expect_edit_comment()
        .with(eq("PRJ-1"), eq("77"), eq(json!({"body": sent})))
        .times(1)
        .returning(|_, _, _| Ok(json!({})));
    let (state_dir, _) = state();
    let mut edit = comment(&tracker, &state_dir);
    edit.update = Some("77");
    edit.send(doc(&[heading("For QA"), paragraph("Open the page.")]))
        .unwrap();
}
