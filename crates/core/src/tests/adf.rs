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

#[test]
fn unmatched_inline_delimiters_stay_plain_text_without_panicking() {
    assert_eq!(first_text("`")["text"], "`");
    assert_eq!(first_text("*")["text"], "*");
    assert_eq!(first_text("**")["text"], "**");
    assert_eq!(first_text("`unclosed")["text"], "`unclosed");
}

#[test]
fn a_fenced_code_block_inside_a_numbered_list_item_becomes_a_code_block() {
    let md = "1. Run the check:\n   ```bash\n   echo hello\n   echo world\n   ```\n2. Done";
    let doc = to_adf(md);
    let list = &doc["content"][0];
    assert_eq!(list["type"], "orderedList");
    let first_item = &list["content"][0]["content"];
    assert_eq!(first_item[0]["type"], "paragraph");
    assert_eq!(first_item[1]["type"], "codeBlock");
    assert_eq!(first_item[1]["attrs"]["language"], "bash");
    assert_eq!(
        first_item[1]["content"][0]["text"],
        "echo hello\necho world"
    );
    assert_eq!(
        list["content"][1]["content"][0]["content"][0]["text"],
        "Done"
    );
}
