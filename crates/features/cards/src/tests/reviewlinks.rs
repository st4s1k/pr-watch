use serde_json::{json, Value};

use super::ReviewLinks;

const BASE: &str = "https://ghe.acme.test/acme/orders/blob/abc1234def";

fn linked(row: Value) -> Value {
    let mut row = row;
    ReviewLinks::of("ghe.acme.test", "acme/orders", "abc1234def").add(&mut row);
    row["link"].clone()
}

#[test]
fn a_row_with_a_file_and_a_line_links_to_that_line_at_the_head_reviewed() {
    assert_eq!(
        linked(json!({"file": "src/a b.rs", "line": 25})),
        json!(format!("{BASE}/src/a%20b.rs#L25"))
    );
}

#[test]
fn a_row_without_a_line_links_to_the_file_and_one_without_a_file_to_nothing() {
    assert_eq!(
        linked(json!({"file": "src/a.rs", "line": null})),
        json!(format!("{BASE}/src/a.rs"))
    );
    assert_eq!(
        linked(json!({"file": "src/a.rs", "line": 0})),
        json!(format!("{BASE}/src/a.rs"))
    );
    assert_eq!(linked(json!({"file": "", "line": 3})), Value::Null);
    assert_eq!(linked(json!({"line": 3})), Value::Null);
}

#[test]
fn no_head_read_means_no_link() {
    let mut row = json!({"file": "a.rs", "line": 1});
    ReviewLinks::of("github.com", "acme/orders", "").add(&mut row);
    assert_eq!(row["link"], Value::Null);
}
