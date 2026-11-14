use super::*;

#[test]
fn both_chats_write_by_the_writing_std_skill() {
    for (name, template) in [("new ticket", NEW_TICKET_TEXT), ("ticket", TICKET_TEXT)] {
        assert_eq!(
            template.matches("prw-writing-std skill").count(),
            1,
            "the {name} chat's prompt names the skill once"
        );
    }
}

#[test]
fn both_chats_first_message_says_you_read_only_the_chat() {
    let state_dir = StateDir::new("/no/such/state");
    for spec in [NEW_TICKET, TICKET] {
        let chat = Chat {
            id: "0a1b2c3d".into(),
            spec: spec.into(),
            args: serde_json::json!({"key": "API-1"}),
            session: String::new(),
            state: "stopped".into(),
            hold: String::new(),
            at: 0,
            last: 0,
            seen: 0,
        };
        let first = text(&state_dir, &chat, "");
        assert!(
            first.contains("only through the chat") && first.contains("is not seen"),
            "{spec}: {first}"
        );
        assert!(first.contains("prw chat 0a1b2c3d say"), "{spec}: {first}");
    }
}
