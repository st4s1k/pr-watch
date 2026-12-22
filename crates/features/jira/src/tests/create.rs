use std::sync::{Arc, Mutex};

use mockall::predicate::eq;
use prw_core::jira::metadata::{FieldSpec, IssueTypeSpec};
use prw_core::jira::ticket::{Person, Ticket};
use prw_core::jira::Fail;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

type Sent = Arc<Mutex<Vec<Value>>>;

const NO_SUCH_TICKET: &str = "PRJ-404";
const NOR_THIS_ONE: &str = "PRJ-405";

fn no_such_ticket() -> Fail {
    Fail::Failed {
        status: Some(404),
        line: "No issue with that key.".into(),
    }
}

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
    let sent = Sent::default();
    let (seen_read, there) = (Arc::clone(&sent), found.clone());
    board
        .expect_read_ticket()
        .returning(move |key, scope| match (key.as_str(), scope) {
            ("PRJ-5", TicketScope::Full) => Ok(Ticket::from_rest(
                json!({"key": "PRJ-5", "fields": {"labels": labels}}),
                None,
                &[],
                false,
            )
            .unwrap()),
            ("PRJ-100", TicketScope::Assignee) => Ok(Ticket::from_rest(
                json!({"key": "PRJ-100", "fields": {"assignee": {"accountId": assignee}}}),
                None,
                &[],
                false,
            )
            .unwrap()),
            (NO_SUCH_TICKET, TicketScope::Facts) => Err(no_such_ticket()),
            ("PRJ-8", TicketScope::Facts) => {
                seen_read.lock().unwrap().push(json!({"kind": "read"}));
                Ok(there[0].clone())
            }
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
        .with(eq("PRJ"), eq(Some(tk("PRJ-100"))), eq(10))
        .returning(move |_, _, _| Ok(found.clone()));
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
            if [NO_SUCH_TICKET, NOR_THIS_ONE].contains(&outward.as_str()) {
                return Err(no_such_ticket());
            }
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

fn made_before(key: &str, links: &Value) -> Vec<Ticket> {
    vec![Ticket::from_rest(
        json!({"key": key,
        "fields": {"summary": "A task", "parent": {"key": "PRJ-100"}, "issuelinks": links}}),
        None,
        &[],
        false,
    )
    .unwrap()]
}

fn link(name: &str, side: &str, key: &str) -> Value {
    json!({"type": {"name": name}, side: {"key": key}})
}

fn run_again(links: &Value, relates: &str) -> (String, Vec<Value>) {
    let (board, sent) = board("me-1", &[], made_before("PRJ-8", links));
    let mut again = create(&board, "Its text");
    again.relates = Some(relates);
    let out = again.make().unwrap();
    let mut sent = sent.lock().unwrap().clone();
    assert_eq!(sent.remove(0), json!({"kind": "read"}), "the links first");
    (out, sent)
}

fn relates(from: &str, to: &str) -> Value {
    json!({"kind": "link", "link": "Relates", "inward": from, "outward": to})
}

#[test]
fn a_ticket_made_already_is_not_made_again() {
    let (board, sent) = board("me-1", &[], made_before("PRJ-8", &json!([])));
    let out = create(&board, "Its text").make().unwrap();
    assert!(
        out.contains("Already there PRJ-8 https://jira.test/browse/PRJ-8"),
        "{out}"
    );
    assert!(!out.contains("linked"), "{out}");
    assert!(sent.lock().unwrap().is_empty(), "its links are not read");
}

#[test]
fn a_ticket_made_already_gets_the_links_it_does_not_have() {
    let (out, sent) = run_again(&json!([]), "PRJ-6,PRJ-7");
    assert_eq!(sent, [relates("PRJ-8", "PRJ-6"), relates("PRJ-8", "PRJ-7")]);
    assert!(
        out.ends_with("Already there PRJ-8 https://jira.test/browse/PRJ-8\nlinked: PRJ-6, PRJ-7\n"),
        "{out}"
    );
}

#[test]
fn a_link_the_ticket_has_on_either_side_is_not_sent_again() {
    for side in ["inwardIssue", "outwardIssue"] {
        let there = json!([link("Relates", side, "PRJ-6")]);
        let (out, sent) = run_again(&there, "PRJ-6,PRJ-7");
        assert_eq!(sent, [relates("PRJ-8", "PRJ-7")]);
        assert!(out.ends_with("\nlinked: PRJ-7\n"), "{out}");

        let (out, sent) = run_again(&there, "PRJ-6");
        assert!(sent.is_empty(), "{sent:?}");
        assert!(!out.contains("linked"), "{out}");
    }
}

#[test]
fn a_link_of_another_type_does_not_count_as_related() {
    let there = json!([link("Blocks", "outwardIssue", "PRJ-6")]);
    let (_, sent) = run_again(&there, "PRJ-6");
    assert_eq!(sent, [relates("PRJ-8", "PRJ-6")]);
}

#[test]
fn a_bad_related_key_is_refused_before_a_ticket_is_made() {
    for dry_run in [false, true] {
        let (board, sent) = board("me-1", &[], Vec::new());
        let mut asked = create(&board, "Its text");
        asked.relates = Some("PRJ-6,not a key");
        asked.dry_run = dry_run;
        let refused = asked.make().unwrap_err();
        assert!(refused.line.contains("not a key"), "{refused}");
        assert!(sent.lock().unwrap().is_empty());
    }
}

#[test]
fn a_link_that_fails_is_named_with_its_ticket_after_the_others_are_sent() {
    let (board, sent) = board("me-1", &[], Vec::new());
    let mut asked = create(&board, "Its text");
    asked.relates = Some("PRJ-404,PRJ-6,PRJ-405");
    let failed = asked.make().unwrap_err();
    assert!(
        failed
            .line
            .starts_with("PRJ-9 is made, its link to PRJ-404 failed: No issue with that key, its link to PRJ-405 failed: No issue with that key. "),
        "{failed}"
    );
    assert!(!failed.line.contains("PRJ-6"), "{failed}");
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent[0]["kind"], "create");
    assert_eq!(
        sent[1..],
        [
            relates("PRJ-9", "PRJ-404"),
            relates("PRJ-9", "PRJ-6"),
            relates("PRJ-9", "PRJ-405")
        ]
    );
}

#[test]
fn links_that_cannot_be_read_are_an_error_and_nothing_is_sent() {
    let (board, sent) = board("me-1", &[], made_before(NO_SUCH_TICKET, &json!([])));
    let mut again = create(&board, "Its text");
    again.relates = Some("PRJ-6");
    let failed = again.make().unwrap_err();
    assert!(
        failed.line.starts_with(
            "PRJ-404 is made, its links could not be read: No issue with that key. Run"
        ),
        "{failed}"
    );
    assert!(sent.lock().unwrap().is_empty());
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
