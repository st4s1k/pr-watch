use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::MockTicketBoard;
use prw_jira::Section;
use serde_json::{json, Value};

use super::Qa;
use crate::rules::firstcomment::FirstComment;

fn read(nodes: Vec<Value>) -> Qa {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://j.test".into());
    board.expect_comments().returning(move |_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "5",
            "body": {"type": "doc", "version": 1, "content": nodes},
        }))])
    });
    Qa::read(&board, "ABC-12").unwrap()
}

fn paragraph(text: &str) -> Value {
    json!({"type": "paragraph", "content": [{"type": "text", "text": text}]})
}

fn noted(note: &str) -> Qa {
    read(vec![
        Section { name: "Status" }.heading(),
        Section { name: "For QA" }.heading(),
        paragraph(note),
    ])
}

fn labelled(line: &str) -> Qa {
    read(vec![Section { name: "Status" }.heading(), paragraph(line)])
}

fn told(read: &Qa) -> &'static str {
    match read {
        Qa::Can => "can",
        Qa::Cannot => "cannot",
        Qa::Empty(_) => "empty",
    }
}

#[test]
fn the_apps_first_comment_reads_as_qa_empty() {
    let read = read(FirstComment::nodes());
    assert!(
        matches!(&read, Qa::Empty(link) if link == "https://j.test/browse/ABC-12?focusedCommentId=5")
    );
}

#[test]
fn only_a_note_whose_first_word_is_a_negation_says_qa_cannot_test_it() {
    let notes = [
        ("Note: log in as an admin first", "can"),
        ("Now the cart shows the price", "can"),
        ("Notifications arrive after login", "can"),
        ("Non-admin users see the button", "can"),
        ("Yes: open the cart.", "can"),
        ("No", "cannot"),
        ("No.", "cannot"),
        ("No: test code only", "cannot"),
        ("None", "cannot"),
        ("Nothing to test", "cannot"),
        ("Not testable by QA", "cannot"),
        ("No: not yet", "empty"),
    ];
    let reads: Vec<(&str, &str)> = notes
        .iter()
        .map(|(note, _)| (*note, told(&noted(note))))
        .collect();
    assert_eq!(reads, notes);
}

#[test]
fn a_note_on_the_label_line_reads_by_its_first_word() {
    assert_eq!(told(&labelled("Can QA test it: No.")), "cannot");
    assert_eq!(
        told(&labelled("Can QA test it: Yes, notifications only")),
        "can"
    );
}

#[test]
fn a_status_comment_that_says_nothing_for_qa_is_empty_with_its_link() {
    let status = Section { name: "Status" }.heading();
    let for_qa = Section { name: "For QA" }.heading();
    for (why, nodes) in [
        ("no For QA heading", vec![status.clone()]),
        ("nothing under For QA", vec![status.clone(), for_qa.clone()]),
        (
            "not yet in capitals",
            vec![status, for_qa, paragraph("NO: NOT YET")],
        ),
    ] {
        let read = read(nodes);
        assert!(
            matches!(&read, Qa::Empty(link) if link == "https://j.test/browse/ABC-12?focusedCommentId=5"),
            "{why}"
        );
    }
}

#[test]
fn a_ticket_with_no_status_comment_is_empty_with_the_link_of_its_page() {
    let read = read(vec![paragraph("Looks good to me.")]);
    assert!(matches!(&read, Qa::Empty(link) if link == "https://j.test/browse/ABC-12"));
}
