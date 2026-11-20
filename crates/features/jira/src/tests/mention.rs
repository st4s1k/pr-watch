use super::*;

#[test]
fn a_document_mentions_the_person_whose_account_it_names_at_any_depth() {
    let body = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "Can you look "},
        {"type": "mention", "attrs": {"id": "me-id", "text": "@Me"}}]}]});
    assert!(mentions(&body, "me-id"));
    assert!(!mentions(&body, "ana-id"));
    assert!(!mentions(&json!("plain text"), "me-id"));
}
