use serde_json::json;

use super::Line;

fn line(text: &str) -> Line {
    Line::of(&json!({
        "type": "paragraph",
        "content": [{"type": "text", "text": text}]
    }))
}

#[test]
fn a_ticket_key_is_a_capital_led_project_of_capitals_and_digits_then_a_number() {
    let said = line("See ABC-13, aBC-14, a-15, web-2, ABC-x and X2-9.");
    assert_eq!(said.keys(), vec!["ABC-13", "X2-9"]);
}

#[test]
fn a_line_reads_its_written_text_without_the_space_around_it() {
    assert_eq!(line("  Waiting on ABC-13.  ").text(), "Waiting on ABC-13.");
}
