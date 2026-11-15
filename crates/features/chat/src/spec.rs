//! What one use of the chat part gives, as data: its name, the kinds of message its session may show besides the four
//! every chat has, the cards and buttons the page draws, what settles a card, and whether the chat ends with its
//! session. The New ticket chat and the Ticket chat are the two uses.
use prw_core::action::ChatTool;
use prw_core::chat::{Chat, NEW_TICKET, TICKET};
use serde_json::{json, Value};

pub struct Spec {
    pub name: &'static str,
    /// The page's slot above the box ("" for none).
    pub view: &'static str,
    /// Kinds the app puts in the thread for this use, after the four of `ChatTool`.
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
        settles: &["draft"],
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

impl Spec {
    pub fn of(name: &str) -> Option<&'static Spec> {
        SPECS.iter().find(|spec| spec.name == name)
    }

    pub fn tools(&self) -> Vec<&'static str> {
        let own = ChatTool::ALL.iter().map(|tool| tool.as_str());
        own.chain(self.tools.iter().copied()).collect()
    }

    /// The chat as the page needs it: its use's words and cards, no session ids.
    pub fn public(chat: &Chat) -> Value {
        let spec = Self::of(&chat.spec);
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
}
