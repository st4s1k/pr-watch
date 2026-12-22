use serde_json::json;

use super::Swap;
use crate::rules::known::Known;
use crate::rules::part::Part;

fn swapped(text: &str, statuses: &[&str], people: &[&str], status: &str, assignee: &str) -> String {
    let known = Known {
        statuses: statuses.iter().map(|one| (*one).to_string()).collect(),
        people: people.iter().map(|one| (*one).to_string()).collect(),
    };
    let part = Part {
        status: status.into(),
        assignee: assignee.into(),
        ..Part::default()
    };
    let mut node = json!({"type": "paragraph", "content": [{"type": "text", "text": text}]});
    Swap {
        known: &known,
        part: &part,
    }
    .apply(&mut node, text);
    node["content"][0]["text"].as_str().unwrap().to_string()
}

#[test]
fn a_line_naming_one_status_and_one_person_takes_the_parts_own() {
    assert_eq!(
        swapped(
            "ABC-13 is In Progress with Ana",
            &["In Progress", "Ready to Test"],
            &["Ana", "Bo"],
            "Ready to Test",
            "Bo"
        ),
        "ABC-13 is Ready to Test with Bo"
    );
}

#[test]
fn a_name_is_swapped_only_where_it_stands_as_a_whole_word() {
    assert_eq!(
        swapped("Always with Al", &[], &["Al"], "", "Bo"),
        "Always with Bo"
    );
}

#[test]
fn the_longest_status_named_wins_over_one_inside_it() {
    assert_eq!(
        swapped(
            "ABC-13 is Ready to Test",
            &["Test", "Ready to Test"],
            &[],
            "Closed",
            ""
        ),
        "ABC-13 is Closed"
    );
}

#[test]
fn an_empty_known_word_is_never_looked_for() {
    assert_eq!(
        swapped(
            "ABC-13 is In Progress",
            &["", "In Progress"],
            &[],
            "Closed",
            ""
        ),
        "ABC-13 is Closed"
    );
}

#[test]
fn a_part_with_no_assignee_is_nobodys_and_two_statuses_named_swap_neither() {
    assert_eq!(swapped("with Ana", &[], &["Ana"], "", ""), "with nobody");
    assert_eq!(
        swapped(
            "In Progress or Ready to Test",
            &["In Progress", "Ready to Test"],
            &[],
            "Closed",
            ""
        ),
        "In Progress or Ready to Test"
    );
}

#[test]
fn a_status_inside_a_longer_one_at_the_start_of_the_line_is_not_named_again() {
    assert_eq!(
        swapped(
            "Ready to Test is where it stands",
            &["Test", "Ready to Test"],
            &[],
            "Closed",
            ""
        ),
        "Closed is where it stands"
    );
}

#[test]
fn a_part_with_no_status_keeps_the_status_the_line_names() {
    assert_eq!(
        swapped("ABC-13 is In Progress", &["In Progress"], &[], "", ""),
        "ABC-13 is In Progress"
    );
}

#[test]
fn two_names_that_only_touch_are_both_named_so_neither_is_swapped() {
    assert_eq!(
        swapped("Ana (QA)(Bo)", &[], &["Ana (QA)", "(Bo)"], "", "Cy"),
        "Ana (QA)(Bo)"
    );
    assert_eq!(
        swapped("(Bo)(QA) Ana", &[], &["(QA) Ana", "(Bo)"], "", "Cy"),
        "(Bo)(QA) Ana"
    );
}

#[test]
fn a_swap_changes_the_word_and_adds_no_key_to_any_piece_of_the_line() {
    let line = |status: &str| {
        let link = json!({"type": "link", "attrs": {"href": "https://j.test/browse/ABC-32"}});
        json!({"type": "paragraph", "content": [
            {"type": "text", "text": "ABC-32", "marks": [link]},
            {"type": "text", "text": format!(", Ana: {status}.")},
            {"type": "hardBreak"},
            {"type": "text", "text": "Asked twice."}
        ]})
    };
    let known = Known {
        statuses: vec!["Reopened".into(), "Pending".into()],
        people: vec!["Ana".into()],
    };
    let part = Part {
        status: "Pending".into(),
        assignee: "Ana".into(),
        ..Part::default()
    };
    let mut node = line("Reopened");
    Swap {
        known: &known,
        part: &part,
    }
    .apply(&mut node, "ABC-32, Ana: Reopened. Asked twice.");
    assert_eq!(node, line("Pending"));
}
