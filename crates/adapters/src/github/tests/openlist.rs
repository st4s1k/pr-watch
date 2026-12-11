use prw_core::githost::OpenPr;
use prw_types::PrNumber;
use serde_json::json;

use super::OpenList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let list = json!([
        {"number": 7, "title": "Add a door", "author": {"login": "ann"}, "headRefName": "API-1-door", "baseRefName": "main", "state": "OPEN"},
        {"number": 9, "user": {"login": "bob"}},
        {"number": 11}
    ]);
    assert_eq!(
        OpenList::read(list.as_array().unwrap()),
        [
            OpenPr {
                number: PrNumber::new(7),
                title: "Add a door".into(),
                by: "ann".into(),
                head: "API-1-door".into(),
                base: "main".into(),
                state: "OPEN".into(),
            },
            OpenPr {
                number: PrNumber::new(9),
                by: "bob".into(),
                ..OpenPr::default()
            },
            OpenPr {
                number: PrNumber::new(11),
                ..OpenPr::default()
            },
        ]
    );
}

#[test]
fn an_entry_with_no_number_is_left_out() {
    assert_eq!(OpenList::read(&[json!({"title": "x"})]), []);
}
