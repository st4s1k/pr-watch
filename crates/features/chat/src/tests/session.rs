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

#[test]
fn a_chat_with_a_name_arg_names_its_session_so() {
    let dir = std::env::temp_dir().join(format!("prw-chat-name-{}", std::process::id()));
    let state_dir = StateDir::new(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let mut chat = Chat {
        id: "0a1b2c3d".into(),
        spec: "Chat".into(),
        args: json!({"name": "pr-watch-dev"}),
        session: String::new(),
        state: "stopped".into(),
        hold: String::new(),
        at: 0,
        last: 0,
        seen: 0,
    };
    assert_eq!(
        ChatSession::of(&state_dir, &chat).name(&conn),
        "pr-watch-dev"
    );
    chat.args = json!({});
    assert_eq!(
        ChatSession::of(&state_dir, &chat).name(&conn),
        "0a1b2c3d-chat"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
