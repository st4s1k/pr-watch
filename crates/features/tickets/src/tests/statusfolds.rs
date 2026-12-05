use super::*;
use serde_json::json;

fn folds(board: Option<&[&[&str]]>, up_to: &str) -> Folds {
    let all = [
        ("In Progress", "indeterminate"),
        ("Pending", "indeterminate"),
        ("Ready to Test", "indeterminate"),
        ("Testing", "indeterminate"),
        ("Closed", "done"),
    ];
    Folds {
        boards: board
            .map(|columns| {
                let columns = columns
                    .iter()
                    .map(|one| one.iter().map(std::string::ToString::to_string).collect())
                    .collect();
                HashMap::from([("42".to_string(), columns)])
            })
            .unwrap_or_default(),
        cats: all.iter().map(|(n, c)| (n.to_string(), json!(c))).collect(),
        up_to: up_to.into(),
    }
}

fn seen(names: &[&str]) -> Vec<(String, String)> {
    let done = |name: &str| {
        if name == "Closed" {
            "done"
        } else {
            "indeterminate"
        }
    };
    names
        .iter()
        .map(|n| (n.to_string(), done(n).to_string()))
        .collect()
}

const BOARD: &[&[&str]] = &[
    &["In Progress"],
    &["Pending"],
    &["Ready to Test"],
    &["Testing"],
    &["Closed"],
];

fn opened(out: &[(String, bool)]) -> Vec<(&str, bool)> {
    out.iter().map(|(s, o)| (s.as_str(), *o)).collect()
}

#[test]
fn groups_in_board_order_up_to_pending() {
    let out =
        folds(Some(BOARD), "Pending").order("42", &seen(&["Closed", "Ready to Test", "Pending"]));
    assert_eq!(
        opened(&out),
        [
            ("Pending", true),
            ("Ready to Test", false),
            ("Closed", false)
        ]
    );
}

#[test]
fn up_to_testing_opens_ready_to_test() {
    let out = folds(Some(BOARD), "Testing").order(
        "42",
        &seen(&["Closed", "Testing", "Ready to Test", "Pending"]),
    );
    assert_eq!(
        opened(&out),
        [
            ("Pending", true),
            ("Ready to Test", true),
            ("Testing", true),
            ("Closed", false)
        ]
    );
}

#[test]
fn no_board_by_category() {
    let out = folds(None, "Pending").order("42", &seen(&["Closed", "In Progress"]));
    assert_eq!(opened(&out), [("In Progress", true), ("Closed", false)]);
}
