use prw_core::jira::adf;
use serde_json::Value;

use super::Section;

fn nodes(markdown: &str) -> Vec<Value> {
    adf::to_adf(markdown)["content"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_missing_section_opens_at_its_place_in_the_fixed_order() {
    let mut there =
        nodes("#### Status\n\n#### Waiting on\n\nNothing.\n\n#### For QA\n\nNo: not yet");
    for name in ["Not changed", "Summary", "Pull requests"] {
        Section { name }.open(&mut there);
    }
    let headings: Vec<String> = there
        .iter()
        .filter(|node| node["type"] == "heading")
        .map(adf::plain)
        .map(|text| text.trim().to_string())
        .collect();
    assert_eq!(
        headings,
        [
            "Status",
            "Summary",
            "Pull requests",
            "Not changed",
            "Waiting on",
            "For QA"
        ]
    );
}

#[test]
fn added_lines_take_nothing_away_once_and_are_not_added_twice() {
    let section = Section {
        name: "Not changed",
    };
    let mut there = nodes("#### Not changed\n\nNothing.\n\n#### For QA\n\nNo: not yet");
    let line = nodes("- The old export stays.");
    section.add(&mut there, &line);
    section.add(&mut there, &line);
    section.add(&mut there, &nodes("The **old** export stays.\n\nNothing."));
    assert_eq!(
        there,
        nodes("#### Not changed\n\n- The old export stays.\n\n#### For QA\n\nNo: not yet")
    );
}
