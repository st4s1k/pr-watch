use std::sync::{Arc, Mutex};

use mockall::predicate::eq;
use prw_core::jira::metadata::{FieldSpec, IssueTypeSpec};
use prw_core::jira::ticket::{Person, Ticket};
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

type Sent = Arc<Mutex<Vec<Value>>>;

fn board(assignee: &str, labels: &[&str], found: Vec<Ticket>) -> (MockTicketBoard, Sent) {
    let (assignee, labels) = (assignee.to_string(), json!(labels));
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_issue_types().returning(|_| {
        Ok(vec![IssueTypeSpec::from_rest(
            &json!({"id": "10", "name": "Task"}),
        )])
    });
    board.expect_create_fields().returning(|_, _| {
        Ok(vec![FieldSpec::from_rest(&json!({
            "fieldId": "labels",
            "name": "Labels",
            "schema": {"type": "array", "items": "string"}
        }))])
    });
    board
        .expect_read_ticket()
        .returning(move |key, scope| match (key.as_str(), scope) {
            ("PRJ-5", TicketScope::Full) => Ok(Ticket::from_rest(
                &json!({"key": "PRJ-5", "fields": {"labels": labels}}),
                None,
                &[],
                false,
            )
            .unwrap()),
            ("PRJ-100", TicketScope::Assignee) => Ok(Ticket::from_rest(
                &json!({"key": "PRJ-100", "fields": {"assignee": {"accountId": assignee}}}),
                None,
                &[],
                false,
            )
            .unwrap()),
            other => panic!("not asked of Jira: {other:?}"),
        });
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-1".parse().ok(),
            active: true,
            ..Person::default()
        })
    });
    board
        .expect_recent_created()
        .returning(move |_, _| Ok(found.clone()));
    let sent = Sent::default();
    let seen = Arc::clone(&sent);
    board.expect_create_ticket().returning(move |fields| {
        seen.lock()
            .unwrap()
            .push(json!({"kind": "create", "fields": fields}));
        Ok(tk("PRJ-9"))
    });
    let seen_link = Arc::clone(&sent);
    board
        .expect_link_tickets()
        .returning(move |kind, inward, outward| {
            seen_link
                .lock()
                .unwrap()
                .push(json!({"kind": "link", "link": kind, "inward": inward.as_str(), "outward": outward.as_str()}));
            Ok(())
        });
    (board, sent)
}

fn create<'a>(board: &'a MockTicketBoard, text: &str) -> Create<'a> {
    Create {
        board,
        project: "PRJ".into(),
        kind: "Task".into(),
        sibling: "PRJ-5".into(),
        summary: "A task".into(),
        text: text.into(),
        parent: Some("PRJ-100"),
        labels: None,
        relates: None,
        dry_run: false,
    }
}

fn made(assignee: &str, labels: &[&str], text: &str, kept: Option<&str>) -> (String, Value) {
    let (board, sent) = board(assignee, labels, Vec::new());
    let mut asked = create(&board, text);
    asked.labels = kept;
    let out = asked.make().unwrap();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1, "one write");
    assert_eq!(sent[0]["kind"], "create");
    (out, sent[0]["fields"].clone())
}

#[test]
fn a_ticket_under_your_story_is_assigned_to_you() {
    let (out, fields) = made("me-1", &[], "Pin the version.", None);
    assert_eq!(fields["assignee"], json!({"accountId": "me-1"}));
    assert!(out.contains("assignee: you"), "{out}");
}

#[test]
fn a_ticket_under_someone_elses_story_has_no_assignee() {
    let (out, fields) = made("ann-2", &[], "Pin the version.", None);
    assert!(fields.get("assignee").is_none());
    assert!(
        out.contains("assignee: nobody (the story is not yours)"),
        "{out}"
    );
}

#[test]
fn a_sibling_label_is_kept_only_when_the_text_names_it() {
    let (out, fields) = made(
        "me-1",
        &["BE", "team-alpha"],
        "Pin the version in the BE of team-repo-orders.",
        None,
    );
    assert_eq!(fields["labels"], json!(["BE"]));
    assert!(out.contains("labels kept: BE"), "{out}");
    assert!(out.contains("labels left out: team-alpha"), "{out}");
}

#[test]
fn the_labels_the_caller_names_win_over_the_siblings() {
    let (_, fields) = made("me-1", &["BE", "team-alpha"], "Pin it.", Some("BE"));
    assert_eq!(fields["labels"], json!(["BE"]));
}

#[test]
fn a_ticket_made_already_is_not_made_again_and_another_parents_is_made() {
    let found = vec![Ticket::from_rest(
        &json!({"key": "PRJ-8",
        "fields": {"summary": "A task", "parent": {"key": "PRJ-100"}}}),
        None,
        &[],
        false,
    )
    .unwrap()];
    let (board, sent) = board("me-1", &[], found);
    let out = create(&board, "Its text").make().unwrap();
    assert!(out.contains("Already there PRJ-8"), "{out}");
    assert!(sent.lock().unwrap().is_empty());
    let under_other = board_for_other();
    let mut other = create(&under_other, "Its text");
    other.parent = Some("PRJ-7");
    let out = other.make().unwrap();
    assert!(out.contains("created PRJ-9"), "{out}");
}

fn board_for_other() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_issue_types().returning(|_| {
        Ok(vec![IssueTypeSpec::from_rest(
            &json!({"id": "10", "name": "Task"}),
        )])
    });
    board
        .expect_create_fields()
        .returning(|_, _| Ok(Vec::new()));
    board
        .expect_read_ticket()
        .returning(|key, _| Ok(Ticket::stub(key.clone())));
    board.expect_me().returning(|| Ok(Person::default()));
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(Some(tk("PRJ-7"))))
        .returning(|_, _| {
            Ok(vec![Ticket::from_rest(
                &json!({"key": "PRJ-8",
                "fields": {"summary": "A task", "parent": {"key": "PRJ-100"}}}),
                None,
                &[],
                false,
            )
            .unwrap()])
        });
    board
        .expect_create_ticket()
        .times(1)
        .returning(|_| Ok(tk("PRJ-9")));
    board
}

#[test]
fn a_dry_run_sends_nothing_and_a_related_ticket_is_linked() {
    let (board, sent) = board("me-1", &[], Vec::new());
    let mut dry = create(&board, "Its text");
    dry.dry_run = true;
    dry.make().unwrap();
    assert!(sent.lock().unwrap().is_empty());
    let mut related = create(&board, "Its text");
    related.relates = Some("PRJ-6");
    related.make().unwrap();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 2, "the issue, then its link");
    assert_eq!(sent[1]["kind"], "link");
    assert_eq!(sent[1]["outward"], "PRJ-6");
}

#[test]
fn a_table_indented_under_a_numbered_step_is_a_table_inside_that_step() {
    let doc = markdown_to_adf("1. Check:\n   | a | b |\n   |---|---|\n   | 1 | 2 |\n2. Next");
    let list = &doc["content"][0];
    assert_eq!(list["type"], "orderedList");
    let step = &list["content"][0]["content"];
    assert_eq!(step[0]["type"], "paragraph");
    assert_eq!(step[1]["type"], "table");
    assert_eq!(step[1]["content"].as_array().map(Vec::len), Some(2));
    assert_eq!(list["content"][1]["content"][0]["type"], "paragraph");
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::{markdown_to_adf, unwrap};

    fn markdown() -> BoxedStrategy<String> {
        Texts::new()
            .samples(&[
                "A line\ncontinues here\n\n- one\n- two\n\n1. first\n2. second\n",
                "**bold** and *star* and `code`\n```\nfenced\n```\n| a | b |\n|---|---|\n| 1 | 2 |",
                "# Title\ntext  \nmore *x* text",
            ])
            .strategy()
    }

    proptest! {
        #[test]
        fn a_markdown_text_is_unwrapped_and_read_whole(text in markdown()) {
            let _ = unwrap(&text);
            prop_assert!(markdown_to_adf(&text).is_object());
        }
    }
}
