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
