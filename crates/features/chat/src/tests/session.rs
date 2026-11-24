use super::*;

#[test]
fn a_chat_is_idle_after_thirty_minutes_and_not_before() {
    assert!(!ChatSession::idle_over(1000, 1000 + IDLE - 1));
    assert!(ChatSession::idle_over(1000, 1000 + IDLE));
}

#[test]
fn chat_keeps_pasted_tokens_as_typed() {
    let dir = std::env::temp_dir().join(format!("prw-chat-token-{}", std::process::id()));
    let state_dir = StateDir::new(&dir);
    let token = "ATATT3xFfGF0abcDEF-secret";
    let request = json!({
        "texts": [{"name": "log", "text": format!("token {token}")}],
        "files": [],
    });
    let offered = Offered::of(&request);
    let kept = offered.keep(&state_dir, "0a1b2c3d", 4);
    assert_eq!(kept.len(), 1);
    let path = kept[0]["path"].as_str().unwrap();
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        format!("token {token}")
    );
    let told = Offered::told(&format!("here is {token}"), &kept);
    assert!(
        told.starts_with(&format!("here is {token}\n[log: ")),
        "{told}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
