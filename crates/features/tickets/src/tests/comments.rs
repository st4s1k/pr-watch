use super::*;

#[test]
fn a_reply_carries_its_parent_and_a_first_comment_none() {
    let reply = Comments::row("https://j", "A-1", &json!({"id": "8", "parentId": "7"}));
    assert_eq!(reply["parent"], "7");
    let numeric = Comments::row("https://j", "A-1", &json!({"id": "8", "parentId": 7}));
    assert_eq!(numeric["parent"], "7");
    let first = Comments::row("https://j", "A-1", &json!({"id": "7"}));
    assert!(first.get("parent").is_none());
}
