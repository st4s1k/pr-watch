//! What one use of the chat part gives, as data: its name, the kinds of message its session may show besides the four
//! every chat has, the cards and buttons the page draws, what settles a card, and whether the chat ends with its
//! session. The New ticket chat and the Ticket chat are the two uses.
use serde_json::{json, Value};

use crate::store::Chat;

pub const NEW_TICKET: &str = "New ticket";
pub const TICKET: &str = "Ticket";
/// The kinds of message a chat's own session says with `prw chat <id> <kind>`.
pub const BASE_TOOLS: [&str; 4] = ["say", "ask", "changed", "working"];

pub struct Spec {
    pub name: &'static str,
    /// The page's slot above the box ("" for none).
    pub view: &'static str,
    /// Kinds the app puts in the thread for this use, after BASE_TOOLS.
    pub tools: &'static [&'static str],
    /// {kind: labels} of the cards the page draws, only while the card waits.
    pub buttons: &'static [(&'static str, &'static [&'static str])],
    /// Kinds that end a card's wait.
    pub settles: &'static [&'static str],
    /// The chat ends with its session; false: it stays and the next message starts the session again.
    pub ends_with_session: bool,
}

const SPECS: [Spec; 2] = [
    Spec {
        name: NEW_TICKET,
        view: "ticket-draft",
        tools: &[],
        buttons: &[("draft", &["Create in Jira…"])],
        settles: &[],
        ends_with_session: true,
    },
    Spec {
        name: TICKET,
        view: "",
        tools: &["plan", "ticket-needed", "question-for", "pr-ready"],
        buttons: &[
            ("plan", &["Build it"]),
            (
                "ticket-needed",
                &["Open a ticket…", "Chat about it", "Not needed"],
            ),
        ],
        settles: &["status", "pr-ready"],
        ends_with_session: false,
    },
];

pub fn of(name: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|spec| spec.name == name)
}

impl Spec {
    pub fn tools(&self) -> Vec<&'static str> {
        BASE_TOOLS.iter().chain(self.tools).copied().collect()
    }
}

/// The chat as the page needs it: its use's words and cards, no session ids.
pub fn public(chat: &Chat) -> Value {
    let spec = of(&chat.spec);
    let buttons: serde_json::Map<String, Value> = spec
        .map(|spec| {
            spec.buttons
                .iter()
                .map(|(kind, labels)| (kind.to_string(), json!(labels)))
                .collect()
        })
        .unwrap_or_default();
    json!({"id": chat.id, "spec": chat.spec, "state": chat.state, "hold": chat.hold,
        "view": spec.map_or("", |spec| spec.view), "buttons": buttons,
        "settles": spec.map_or(&[][..], |spec| spec.settles),
        "tools": spec.map(Spec::tools).unwrap_or_default(), "borrowed": false,
        "at": prw_core::clock::stamp(chat.at), "last": prw_core::clock::stamp(chat.last)})
}
