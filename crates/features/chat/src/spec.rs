use prw_core::action::ChatTool;
use prw_core::chat::Chat;
use serde_json::{json, Value};

pub struct Spec;

impl Spec {
    const KINDS: [&'static str; 5] = ["plan", "ticket-needed", "question-for", "pr-ready", "draft"];
    const BUTTONS: [(&'static str, &'static [&'static str]); 3] = [
        ("draft", &["Create in Jira…"]),
        ("plan", &["Build it"]),
        (
            "ticket-needed",
            &["Open a ticket…", "Chat about it", "Not needed"],
        ),
    ];
    const SETTLES: [&'static str; 3] = ["draft", "status", "pr-ready"];

    pub fn tools() -> Vec<&'static str> {
        let own = ChatTool::ALL.iter().map(|tool| tool.as_str());
        own.chain(Self::KINDS).collect()
    }

    pub fn public(chat: &Chat) -> Value {
        let buttons: serde_json::Map<String, Value> = Self::BUTTONS
            .iter()
            .map(|(kind, labels)| (kind.to_string(), json!(labels)))
            .collect();
        json!({"id": chat.id, "spec": chat.spec, "state": chat.state, "hold": chat.hold,
            "view": "", "buttons": buttons, "settles": Self::SETTLES,
            "tools": Self::tools(), "borrowed": false,
            "at": prw_core::clock::stamp(chat.at), "last": prw_core::clock::stamp(chat.last)})
    }
}
