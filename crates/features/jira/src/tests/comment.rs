use std::fs;

use mockall::predicate::eq;
use prw_core::jira::ticket::{Comment as JiraComment, Person};
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, kept, paragraph};

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn state() -> (StateDir, std::path::PathBuf) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("prw-comment-{}-{next}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    (StateDir::new(&dir), dir)
}

fn board(there: Vec<JiraComment>) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            active: true,
            ..Person::default()
        })
    });
    board
        .expect_comments()
        .returning(move |_| Ok(there.clone()));
    board
}

fn comment<'a>(board: &'a MockTicketBoard, state_dir: &'a StateDir) -> Comment<'a> {
    Comment {
        board,
        state_dir,
        key: "PRJ-1",
        update: None,
        reply_to: None,
        dry_run: false,
    }
}

fn mine(id: &str, said: &str) -> JiraComment {
    JiraComment::from_rest(&json!({
        "id": id,
        "author": {"accountId": "me-id"},
        "body": doc(&[paragraph(said)]),
    }))
}

#[test]
fn a_comment_is_posted_once_with_its_words_and_kept_as_pr_watchs_own() {
    let mut board = board(vec![
        JiraComment::from_rest(&json!({
            "id": "5",
            "author": {"accountId": "other-id"},
            "body": doc(&[paragraph("A note")]),
        })),
        mine("6", "Other words"),
    ]);
    board
        .expect_add_comment()
        .with(
            eq(tk("PRJ-1")),
            eq(RichText::from(doc(&[paragraph("A note")]))),
            eq(None),
        )
        .times(1)
        .returning(|_, _, _| Ok(JiraComment::from_rest(&json!({"id": "77"}))));
    let (state_dir, dir) = state();
    let said = comment(&board, &state_dir)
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
    let board = board(vec![mine("77", "A note")]);
    let (state_dir, _) = state();
    let said = comment(&board, &state_dir)
        .send(doc(&[paragraph("A note")]))
        .unwrap();
    assert!(said.starts_with("Already there 77 "), "{said}");
}

#[test]
fn a_comment_with_a_mention_posted_already_is_not_posted_again() {
    let there = doc(&[json!({"type": "paragraph", "content": [
        {"type": "text", "text": "Ask "},
        {"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}}]})]);
    let mut board = board(vec![JiraComment::from_rest(&json!({
        "id": "77",
        "author": {"accountId": "me-id"},
        "body": there,
    }))]);
    board.expect_find_people().returning(|_| {
        Ok(vec![Person {
            account_id: "a-1".parse().ok(),
            display_name: "AnnLee".into(),
            active: true,
            ..Person::default()
        }])
    });
    let (state_dir, _) = state();
    let said = comment(&board, &state_dir)
        .send(doc(&[paragraph("Ask @AnnLee")]))
        .unwrap();
    assert!(said.starts_with("Already there 77 "), "{said}");
}

#[test]
fn an_edit_changes_the_comment_in_place_and_asks_nothing_first() {
    let mut board = MockTicketBoard::new();
    board.expect_comment_by_id().returning(|_, _| {
        Ok(JiraComment::from_rest(&json!({
            "id": "77",
            "body": doc(&[paragraph("old")]),
        })))
    });
    board.expect_site().returning(|| "https://jira.test".into());
    board
        .expect_edit_comment()
        .with(
            eq(tk("PRJ-1")),
            eq("77"),
            eq(RichText::from(doc(&[paragraph("A note")]))),
        )
        .times(1)
        .returning(|_, _, _| Ok(JiraComment::default()));
    let (state_dir, _) = state();
    let mut edit = comment(&board, &state_dir);
    edit.update = Some("77");
    let said = edit.send(doc(&[paragraph("A note")])).unwrap();
    assert!(said.starts_with("200 77 "), "{said}");
}

#[test]
fn a_reply_goes_into_the_thread_of_the_comment_it_answers() {
    let mut board = board(Vec::new());
    board
        .expect_comment_by_id()
        .with(eq(tk("PRJ-1")), eq("77"))
        .returning(|_, _| {
            Ok(JiraComment::from_rest(
                &json!({"id": "77", "parentId": "70"}),
            ))
        });
    board
        .expect_add_comment()
        .with(
            eq(tk("PRJ-1")),
            eq(RichText::from(doc(&[paragraph("A note")]))),
            eq(Some(70)),
        )
        .times(1)
        .returning(|_, _, _| {
            Ok(JiraComment::from_rest(
                &json!({"id": "78", "parentId": "70"}),
            ))
        });
    let (state_dir, _) = state();
    let mut reply = comment(&board, &state_dir);
    reply.reply_to = Some("77");
    let said = reply.send(doc(&[paragraph("A note")])).unwrap();
    assert!(said.trim_end().ends_with(" in thread 70"), "{said}");
}

#[test]
fn a_dry_run_shows_the_mention_part_and_writes_nothing() {
    let mut board = MockTicketBoard::new();
    board.expect_find_people().returning(|_| {
        Ok(vec![Person {
            account_id: "a-1".parse().ok(),
            display_name: "AnnLee".into(),
            active: true,
            ..Person::default()
        }])
    });
    let (state_dir, _) = state();
    let mut dry = comment(&board, &state_dir);
    dry.dry_run = true;
    let shown = dry.send(doc(&[paragraph("Ask @AnnLee")])).unwrap();
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown["type"], "doc", "the bare document, as with no name");
    assert_eq!(shown["content"][0]["content"][1]["attrs"]["id"], "a-1");
}

#[test]
fn a_name_jira_does_not_know_posts_nothing() {
    let mut board = MockTicketBoard::new();
    board.expect_find_people().returning(|_| Ok(Vec::new()));
    let (state_dir, _) = state();
    let refused = comment(&board, &state_dir)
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
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_comment_by_id().returning(|_, _| {
        Ok(JiraComment::from_rest(&json!({"id": "77", "body": doc(&[
            heading("For QA"),
            paragraph("By hand (PRJ-2): run the nightly job"),
        ])})))
    });
    let sent = doc(&[
        heading("For QA"),
        paragraph("Open the page."),
        paragraph("By hand (PRJ-2): run the nightly job"),
    ]);
    board
        .expect_edit_comment()
        .with(eq(tk("PRJ-1")), eq("77"), eq(RichText::from(sent)))
        .times(1)
        .returning(|_, _, _| Ok(JiraComment::default()));
    let (state_dir, _) = state();
    let mut edit = comment(&board, &state_dir);
    edit.update = Some("77");
    edit.send(doc(&[heading("For QA"), paragraph("Open the page.")]))
        .unwrap();
}

#[test]
fn a_comment_waits_while_another_holds_the_comment_lock() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let (state_dir, dir) = state();
    let held = prw_core::filelock::FileLock::wait(&state_dir.comment_lock()).unwrap();
    let done = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&done);
    let moved = state_dir.clone();
    let writer = std::thread::spawn(move || {
        let board = board(vec![mine("77", "A note")]);
        comment(&board, &moved)
            .send(doc(&[paragraph("A note")]))
            .unwrap();
        seen.store(true, Ordering::SeqCst);
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !done.load(Ordering::SeqCst),
        "the post went ahead of the lock"
    );
    drop(held);
    writer.join().unwrap();
    assert!(done.load(Ordering::SeqCst));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_sessions_status_comment_goes_into_the_apps_one() {
    let nodes = |summary: &[Value]| {
        let mut all = vec![heading("Status")];
        all.extend(summary.iter().cloned());
        all.extend([heading("For QA"), paragraph("No: not yet")]);
        doc(&all)
    };
    let mut board = board(vec![JiraComment::from_rest(&json!({
        "id": "77",
        "author": {"accountId": "me-id"},
        "body": nodes(&[]),
    }))]);
    let summary = [heading("Summary"), paragraph("Adds the price.")];
    board
        .expect_edit_comment()
        .with(
            eq(tk("PRJ-1")),
            eq("77"),
            eq(RichText::from(nodes(&summary))),
        )
        .times(1)
        .returning(|_, _, _| Ok(JiraComment::default()));
    let (state_dir, dir) = state();
    let mut sent = vec![heading("Status")];
    sent.extend(summary.iter().cloned());
    sent.extend([heading("For QA"), paragraph("Open the page.")]);
    let said = comment(&board, &state_dir).send(doc(&sent)).unwrap();
    assert_eq!(
        said,
        "200 77 https://jira.test/browse/PRJ-1?focusedCommentId=77\n"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_reply_with_the_same_text_in_another_thread_is_posted() {
    let there = vec![JiraComment::from_rest(&json!({
        "id": "11",
        "parentId": "10",
        "author": {"accountId": "me-id"},
        "body": doc(&[paragraph("Done.")]),
    }))];
    let mut board = board(there);
    board
        .expect_comment_by_id()
        .with(eq(tk("PRJ-1")), eq("20"))
        .returning(|_, _| Ok(JiraComment::from_rest(&json!({"id": "20"}))));
    board
        .expect_add_comment()
        .with(
            eq(tk("PRJ-1")),
            eq(RichText::from(doc(&[paragraph("Done.")]))),
            eq(Some(20)),
        )
        .times(1)
        .returning(|_, _, _| {
            Ok(JiraComment::from_rest(
                &json!({"id": "21", "parentId": "20"}),
            ))
        });
    let (state_dir, dir) = state();
    let mut reply = comment(&board, &state_dir);
    reply.reply_to = Some("20");
    let said = reply.send(doc(&[paragraph("Done.")])).unwrap();
    assert!(said.starts_with("200 21 "), "{said}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_reply_with_the_same_text_in_the_same_thread_is_skipped() {
    let there = vec![JiraComment::from_rest(&json!({
        "id": "11",
        "parentId": "10",
        "author": {"accountId": "me-id"},
        "body": doc(&[paragraph("Done.")]),
    }))];
    let mut board = board(there);
    board
        .expect_comment_by_id()
        .with(eq(tk("PRJ-1")), eq("10"))
        .returning(|_, _| Ok(JiraComment::from_rest(&json!({"id": "10"}))));
    let (state_dir, dir) = state();
    let mut reply = comment(&board, &state_dir);
    reply.reply_to = Some("10");
    let said = reply.send(doc(&[paragraph("Done.")])).unwrap();
    assert!(said.starts_with("Already there 11 "), "{said}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_top_level_comment_is_posted_when_a_thread_has_the_same_text() {
    let there = vec![JiraComment::from_rest(&json!({
        "id": "11",
        "parentId": "10",
        "author": {"accountId": "me-id"},
        "body": doc(&[paragraph("Done.")]),
    }))];
    let mut board = board(there);
    board
        .expect_add_comment()
        .with(
            eq(tk("PRJ-1")),
            eq(RichText::from(doc(&[paragraph("Done.")]))),
            eq(None),
        )
        .times(1)
        .returning(|_, _, _| Ok(JiraComment::from_rest(&json!({"id": "30"}))));
    let (state_dir, dir) = state();
    let said = comment(&board, &state_dir)
        .send(doc(&[paragraph("Done.")]))
        .unwrap();
    assert!(said.starts_with("200 30 "), "{said}");
    let _ = fs::remove_dir_all(dir);
}
