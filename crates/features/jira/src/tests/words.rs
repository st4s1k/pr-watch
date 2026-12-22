use prw_core::jira::adf;
use prw_types::TicketKey;
use serde_json::{json, Value};

use super::*;
use crate::docs::{heading, memory, paragraph};
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;

fn text(nodes: &[Value]) -> String {
    adf::plain(&json!({"type": "doc", "content": nodes}))
}

fn story() -> TicketKey {
    "ABC-12".parse().unwrap()
}

fn comment() -> Vec<Value> {
    vec![
        heading("Status"),
        heading("Summary"),
        paragraph("The old summary."),
        heading("Differs from the ticket"),
        paragraph("Nothing."),
        heading("Not changed"),
        paragraph("The price stays."),
        heading("For QA"),
        paragraph("No: not yet"),
    ]
}

#[test]
fn each_section_of_the_file_goes_into_its_own_section() {
    let words = Words::parse(
        "#### summary\nThe new summary.\n\n#### Differs from the ticket\nTwo columns.\n\n#### Not changed\nThe tax stays.\n\n#### For QA\nYes: open the cart.",
        None,
    )
    .unwrap();
    let said = text(&words.apply(&comment()));
    for (there, gone) in [
        ("The new summary.", "The old summary."),
        ("Two columns.", "Nothing."),
        ("Yes: open the cart.", "No: not yet"),
    ] {
        assert!(said.contains(there) && !said.contains(gone), "{said}");
    }
    assert!(
        said.contains("The price stays.") && said.contains("The tax stays."),
        "{said}"
    );
    let again = words.apply(&words.apply(&comment()));
    assert_eq!(again, words.apply(&comment()));
}

#[test]
fn a_file_for_one_section_needs_no_heading() {
    let words = Words::parse("Yes: open the cart.", Some(HEADING)).unwrap();
    let said = text(&words.apply(&comment()));
    assert!(
        said.contains("Yes: open the cart.") && !said.contains("not yet"),
        "{said}"
    );
}

#[test]
fn a_file_with_no_known_section_is_refused_and_names_them() {
    for file in ["Two columns.", "#### Waiting on\nAna.", "", "#### For QA\n"] {
        let refused = Words::parse(file, None).unwrap_err().line;
        assert!(
            refused.contains("`none`") || refused.contains("has no words"),
            "{file}: {refused}"
        );
    }
    let refused = Words::parse("#### Waiting on\nAna.", None)
        .unwrap_err()
        .line;
    for name in SECTIONS {
        assert!(refused.contains(name), "{refused}");
    }
}

#[test]
fn words_given_while_others_wait_are_kept_and_only_the_sent_ones_are_dropped() {
    let conn = memory();
    let one = Words::parse("#### Not changed\nThe tax stays.", None).unwrap();
    let two = Words::parse("#### Summary\nNew.", None).unwrap();
    one.keep(&conn, &story()).unwrap();
    let sent = Words::read(&conn, &story()).unwrap();
    two.keep(&conn, &story()).unwrap();
    assert_eq!(Words::read(&conn, &story()).unwrap().0.len(), 2);
    sent.forget(&conn, &story()).unwrap();
    assert_eq!(Words::read(&conn, &story()).unwrap(), two);
    two.forget(&conn, &story()).unwrap();
    assert!(Words::read(&conn, &story()).unwrap().is_empty());
    assert_eq!(
        Keep::on(&conn).notes(STORY_LINES).unwrap(),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn words_that_cannot_be_read_for_a_moment_are_neither_replaced_nor_dropped() {
    let conn = memory();
    let one = Words::parse("#### Not changed\nThe tax stays.", None).unwrap();
    let two = Words::parse("#### Summary\nNew.", None).unwrap();
    one.keep(&conn, &story()).unwrap();
    let before = Keep::on(&conn).notes(STORY_LINES).unwrap();

    TestDb::hide_note(&conn, STORY_LINES, "ABC-12 words").unwrap();
    let kept = two.keep(&conn, &story());
    let forgotten = one.forget(&conn, &story());
    TestDb::show_note(&conn, STORY_LINES, "ABC-12 words").unwrap();

    assert_eq!(Keep::on(&conn).notes(STORY_LINES).unwrap(), before);
    assert!(kept.is_err() && forgotten.is_err());
}

#[test]
fn forget_does_not_panic_when_the_note_was_swept_or_replaced() {
    let conn = memory();
    let one = Words::parse("#### Not changed\nThe tax stays.", None).unwrap();
    let two = Words::parse("#### Summary\nNew.", None).unwrap();
    one.keep(&conn, &story()).unwrap();
    let sent = Words::read(&conn, &story()).unwrap();
    Keep::on(&conn)
        .note_del(STORY_LINES, "ABC-12 words")
        .unwrap();
    sent.forget(&conn, &story()).unwrap();
    assert!(Words::read(&conn, &story()).unwrap().is_empty());
    two.keep(&conn, &story()).unwrap();
    sent.forget(&conn, &story()).unwrap();
    assert_eq!(Words::read(&conn, &story()).unwrap(), two);
}

#[test]
fn concurrent_keep_calls_across_connections_lose_no_words() {
    let dir = fresh_dir("prw-words-keep");
    let path = dir.join("pr-watch.db");
    let first = prw_store::store::open(&path).unwrap();
    let second = prw_store::store::open(&path).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    std::thread::scope(|scope| {
        for (tag, conn) in [("a", first), ("b", second)] {
            let barrier = std::sync::Arc::clone(&barrier);
            scope.spawn(move || {
                barrier.wait();
                for n in 0..25 {
                    let text = format!("#### Not changed\nLine {tag}-{n}.");
                    Words::parse(&text, None)
                        .unwrap()
                        .keep(&conn, &story())
                        .unwrap();
                }
            });
        }
    });
    let conn = prw_store::store::open(&path).unwrap();
    assert_eq!(Words::read(&conn, &story()).unwrap().0.len(), 50);
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn qa_marks_written_and_none_and_clears_by_kind() {
    let conn = memory();
    let story = story();
    assert!(!Words::qa_settled(&conn, &story).unwrap());

    Words::mark_qa_written(&conn, &story).unwrap();
    assert!(Words::qa_settled(&conn, &story).unwrap());
    Words::clear_qa_none(&conn, &story);
    assert!(
        Words::qa_settled(&conn, &story).unwrap(),
        "clearing none leaves written"
    );
    Words::clear_qa_written(&conn, &story);
    assert!(!Words::qa_settled(&conn, &story).unwrap());

    Words::mark_qa_none(&conn, &story).unwrap();
    assert!(Words::qa_settled(&conn, &story).unwrap());
    Words::clear_qa_written(&conn, &story);
    assert!(
        Words::qa_settled(&conn, &story).unwrap(),
        "clearing written leaves none"
    );
    Words::clear_qa_none(&conn, &story);
    assert!(!Words::qa_settled(&conn, &story).unwrap());

    Words::mark_qa_none(&conn, &story).unwrap();
    Words::clear_qa(&conn, &story);
    assert!(!Words::qa_settled(&conn, &story).unwrap());
}
