use crate::tickets::{key_compares, reset_key_compares, Tickets};
use serde_json::json;

fn parsed(said: &serde_json::Value) -> Tickets {
    Tickets::parse(&said.to_string()).unwrap()
}

#[test]
fn the_keys_are_listed_with_compares_that_grow_by_the_rows_not_by_their_product() {
    let rows: Vec<_> = (1..=2000)
        .map(|n| json!({"key": format!("PRJ-{n}")}))
        .collect();
    let tickets = parsed(&json!({"login": true, "groups": [{"id": "s1", "rows": rows}]}));

    reset_key_compares();
    let keys = tickets.keys();

    assert_eq!(keys.len(), 2000);
    assert!(key_compares() <= 2000, "{}", key_compares());
}

#[test]
fn a_key_listed_twice_comes_once_at_its_first_place_and_an_empty_key_is_left_out() {
    let tickets = parsed(&json!({"login": true, "groups": [
        {"id": "s1", "rows": [
            {"key": "API-1", "title": "Story", "subtasks": [
                {"key": "API-2", "title": "Sub"},
                {"key": ""},
                {"key": "API-1"}]},
            {"key": "WEB-1", "title": "Web"}],
         "sprints": [{"id": "s1-todo", "rows": [{"key": "WEB-2"}, {"key": "API-2"}]}]},
        {"id": "s2", "rows": [{"key": "API-2"}, {"key": "OPS-1"}]}]}));

    assert_eq!(
        tickets.keys(),
        ["API-1", "API-2", "WEB-1", "WEB-2", "OPS-1"]
    );
    let lines: Vec<(String, String)> = tickets
        .lines()
        .into_iter()
        .map(|line| (line.key, line.title))
        .collect();
    assert_eq!(
        lines,
        [
            ("API-1".into(), "Story".into()),
            ("API-2".into(), "Sub".into()),
            ("WEB-1".into(), "Web".into()),
            ("WEB-2".into(), String::new()),
            ("OPS-1".into(), String::new()),
        ]
    );
}
