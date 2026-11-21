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
            args: serde_json::json!({"key": "PRJ-1"}),
            session: String::new(),
            state: "stopped".into(),
            hold: String::new(),
            at: 0,
            last: 0,
            seen: 0,
        };
        let first = Context::of(&state_dir, &chat).text("", &[]);
        assert!(
            first.contains("only through the chat") && first.contains("is not seen"),
            "{spec}: {first}"
        );
        assert!(first.contains("prw chat 0a1b2c3d say"), "{spec}: {first}");
    }
}

#[test]
fn the_thread_so_far_skips_app_lines_and_keeps_the_newest_40() {
    let mut thread: Vec<Value> = (0..45)
        .map(|n| serde_json::json!({"who": "you", "kind": "say", "text": format!("m{n}"), "fields": {}}))
        .collect();
    thread.insert(
        3,
        serde_json::json!({"who": "app", "kind": "status", "text": "app line", "fields": {}}),
    );
    let said = Context::so_far(&thread);
    let lines: Vec<&str> = said
        .lines()
        .filter(|one| one.starts_with("You: "))
        .collect();
    assert_eq!(lines.len(), 40);
    assert!(!said.contains("app line"));
    assert_eq!(lines.last(), Some(&"You: m44"));
    assert_eq!(Context::so_far(&[]), "");
}

#[test]
fn the_newest_message_goes_in_whole_and_older_ones_are_cut() {
    let long = "x".repeat(2000);
    let thread: Vec<Value> = [&long, &long]
        .iter()
        .map(|text| serde_json::json!({"who": "you", "kind": "say", "text": text, "fields": {}}))
        .collect();
    let said = Context::so_far(&thread);
    let lines: Vec<&str> = said
        .lines()
        .filter(|one| one.starts_with("You: "))
        .collect();
    assert_eq!(lines[0].len(), "You: ".len() + 800);
    assert_eq!(lines[1].len(), "You: ".len() + 2000);
}

#[test]
fn the_ticket_chat_moves_its_ticket_and_edits_its_status_comment_only_on_ask() {
    for word in ["transition", "line", "row", "qa"] {
        assert!(
            TICKET_TEXT.contains(&format!("prw jira {word} {{key}}")),
            "the Ticket chat is told `prw jira {word} {{key}}`"
        );
    }
    let asked = TICKET_TEXT
        .split(". ")
        .find(|sentence| sentence.contains("prw jira transition {key}"))
        .expect("the sentence that gives the words");
    assert!(
        TICKET_TEXT.contains("Only on your user's ask, and never by yourself:"),
        "{asked}"
    );
    assert!(TICKET_TEXT.contains("you write nothing else to Jira"));
    assert!(!NEW_TICKET_TEXT.contains("prw jira"));
}
