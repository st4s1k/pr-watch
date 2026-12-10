use serde_json::json;

use crate::jira::adf::to_adf;

fn first_text(body: &str) -> serde_json::Value {
    to_adf(body)["content"][0]["content"][0].clone()
}

#[test]
fn a_link_whose_label_is_code_is_one_code_marked_link() {
    let node = first_text("[`Foo.bar`](https://example.com/Foo.java)");
    assert_eq!(node["text"], "Foo.bar");
    let marks = node["marks"].as_array().unwrap();
    assert!(marks.contains(&json!({"type": "code"})));
    assert!(
        marks.contains(&json!({"type": "link", "attrs": {"href": "https://example.com/Foo.java"}}))
    );
    assert_eq!(marks.len(), 2);
}

#[test]
fn a_web_address_used_as_its_own_label_has_one_link_mark() {
    let node = first_text("[https://example.com/x](https://example.com/x)");
    assert_eq!(node["text"], "https://example.com/x");
    assert_eq!(node["marks"].as_array().unwrap().len(), 1);
}
