// What My tickets keeps beside its list: the words you typed in an answer box, the answers that went and the ones `prw` refused,
// the asks for a ticket (`GET /api/newticket/needed`), the drafts a question names (`GET /api/tickets/draft`) and the presses
// that go through the Settings tools' door (a question for others, a decision, Open a ticket, Not needed). Drawing never sends:
// it asks here, and the window sends after the frame (`flush`), then takes what came (`poll`).
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The address of the asks for a ticket.
const NEEDED: &str = "/api/newticket/needed";

/// What `GET /api/newticket/needed` gives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NeededAnswer {
    #[serde(deserialize_with = "null_default")]
    pub asks: Vec<NeededAsk>,
}

/// One ask of a ticket's session: a ticket it says is needed, with what, why and where it comes from. `state` is `open` until
/// a chat has it (`chat`) or the ticket is made (`created`), when `line` says so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NeededAsk {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    /// The story the ticket would be a subtask of.
    #[serde(deserialize_with = "null_default")]
    pub story: String,
    #[serde(deserialize_with = "null_default")]
    pub what: String,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    /// When it was asked, as `YYYY-MM-DDTHH:MM:SSZ`.
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    /// "A ticket is needed".
    #[serde(deserialize_with = "null_default")]
    pub say: String,
    /// "asked again" when it was asked more than once, else empty.
    #[serde(deserialize_with = "null_default")]
    pub again: String,
    #[serde(deserialize_with = "null_default")]
    pub from: String,
    /// What a chat that has it or a ticket made from it says.
    #[serde(deserialize_with = "null_default")]
    pub line: String,
}

impl NeededAsk {
    /// Nobody has it yet: Open a ticket, Chat about it and Not needed show.
    pub fn is_open(&self) -> bool {
        self.state == "open"
    }
}

/// A draft file of a ticket's session, as `GET /api/tickets/draft` gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Draft {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

/// A press through the Settings tools' door: what it posts and under which key its words are kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskPress {
    /// Send to the session: your answer to a question for others, with the link to where it was decided.
    Question {
        key: String,
        id: String,
        text: String,
        link: String,
    },
    /// Decide: an agreement made outside Jira, kept as the story's decision with its link.
    Decision {
        key: String,
        text: String,
        link: String,
    },
    /// Open a ticket (`how` is `open`: the chat drafts at once) or Chat about it (`chat`: it talks first).
    Open { id: String, how: &'static str },
    /// Not needed.
    Dismiss { id: String },
}

impl AskPress {
    /// The key the press's words are kept under: the control it came from.
    pub fn id(&self) -> String {
        match self {
            AskPress::Question { key, id, .. } => format!("question {key}/{id}"),
            AskPress::Decision { key, .. } => format!("decision {key}"),
            AskPress::Open { id, .. } | AskPress::Dismiss { id } => format!("needed {id}"),
        }
    }

    /// The address and the body of the page's own press.
    fn request(&self) -> (&'static str, serde_json::Value) {
        use serde_json::json;
        match self {
            AskPress::Question {
                key,
                id,
                text,
                link,
            } => (
                "/api/tickets/question",
                json!({"key": key, "id": id, "text": text, "link": link}),
            ),
            AskPress::Decision { key, text, link } => (
                "/api/tickets/decision",
                json!({"key": key, "text": text, "link": link}),
            ),
            AskPress::Open { id, how } => {
                ("/api/newticket/needed/open", json!({"id": id, "how": how}))
            }
            AskPress::Dismiss { id } => ("/api/newticket/needed/dismiss", json!({"id": id})),
        }
    }
}

/// The state beside My tickets' list.
#[derive(Default)]
pub struct TicketAsks {
    /// The asks for a ticket, read with each read of the list.
    pub needed: Feed<NeededAnswer>,
    drafts: BTreeMap<String, Feed<Draft>>,
    /// Drafts to read, asked for by an open fold this frame.
    to_read: Vec<(String, String)>,
    /// Words in a box, by the box's id.
    typed: BTreeMap<String, String>,
    /// The answers that went and wait for the list to show them, by the question's ticket: what was written.
    sent: BTreeMap<String, String>,
    /// Why `prw` refused an answer, by the question's ticket.
    refused: BTreeMap<String, String>,
    presses: Presses,
    outbox: Vec<AskPress>,
    /// The asks whose chat `prw` opened (Open a ticket, Chat about it): the window shows each in the Chat pane.
    opened: Vec<String>,
}

impl TicketAsks {
    /// The asks whose New ticket chat was opened since the last call.
    pub fn take_opened(&mut self) -> Vec<String> {
        std::mem::take(&mut self.opened)
    }

    /// Reads the asks for a ticket: now, or after the read in flight.
    pub fn read_needed(&mut self, prw: &dyn Prw) {
        self.needed.reread(|| prw.tool_read(NEEDED.into()));
    }

    /// The words in the box `id`, to type into.
    pub fn text(&mut self, id: &str) -> &mut String {
        self.typed.entry(id.to_string()).or_default()
    }

    /// The words in the box `id` as the box starts with them, `first` when nothing was typed yet.
    pub fn text_from(&mut self, id: &str, first: &str) -> &mut String {
        self.typed
            .entry(id.to_string())
            .or_insert_with(|| first.to_string())
    }

    /// Takes the words of the box `id` away: they were sent.
    pub fn take_text(&mut self, id: &str) -> String {
        self.typed.remove(id).unwrap_or_default()
    }

    /// An answer under the question of `key` went: its words stand in the box's place until the list shows it.
    pub fn sent(&mut self, key: &str, text: String) {
        self.refused.remove(key);
        self.sent.insert(key.to_string(), text);
    }

    /// The words of the answer under `key` that went and wait for the list.
    pub fn sent_for(&self, key: &str) -> Option<&str> {
        self.sent.get(key).map(String::as_str)
    }

    /// `prw` refused the answer under `key` for `why`: the box comes back with what was written, and the reason under it.
    pub fn unsent(&mut self, key: &str, text: &str, why: String) {
        self.sent.remove(key);
        self.typed.insert(format!("answer {key}"), text.to_string());
        self.refused.insert(key.to_string(), why);
    }

    /// Says why a press of the control `id` was not made, or was refused.
    pub fn refuse(&mut self, id: &str, why: String) {
        self.refused.insert(id.to_string(), why);
    }

    /// Forgets what was said against the control `id`: it is pressed again.
    pub fn clear_refusal(&mut self, id: &str) {
        self.refused.remove(id);
    }

    /// The reason `prw` refused the answer under `key`.
    pub fn refused_for(&self, key: &str) -> Option<&str> {
        self.refused.get(key).map(String::as_str)
    }

    /// A list came in: the answers that went are in it now.
    pub fn listed(&mut self) {
        self.sent.clear();
    }

    /// Asks for a press through the Settings tools' door.
    pub fn press(&mut self, press: AskPress) {
        self.outbox.push(press);
    }

    /// What the last press of the control `id` said, in the words of `prw`.
    pub fn said(&self, id: &str) -> Option<&Said> {
        self.presses.said(id)
    }

    /// Forgets what the last press of the control `id` said.
    pub fn forget(&mut self, id: &str) {
        self.presses.forget(id);
    }

    /// Whether a press of the control `id` is on its way.
    pub fn is_pressing(&self, id: &str) -> bool {
        self.presses.is_flying(id)
    }

    /// The draft `name` of ticket `key`, as far as it was read: its feed, none until an open fold asked for it.
    pub fn draft(&self, key: &str, name: &str) -> Option<&Feed<Draft>> {
        self.drafts.get(&Self::draft_id(key, name))
    }

    /// An open fold wants the draft read, once.
    pub fn want_draft(&mut self, key: &str, name: &str) {
        let id = Self::draft_id(key, name);
        let pending = self.to_read.iter().any(|(k, n)| k == key && n == name);
        if !self.drafts.contains_key(&id) && !pending {
            self.to_read.push((key.to_string(), name.to_string()));
        }
    }

    fn draft_id(key: &str, name: &str) -> String {
        format!("{key}/{name}")
    }

    /// The address that reads a draft.
    pub fn draft_path(key: &str, name: &str) -> String {
        let name: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                    c.to_string()
                } else {
                    format!("%{:02X}", c as u32 as u8)
                }
            })
            .collect();
        format!("/api/tickets/draft?key={key}&name={name}")
    }

    /// Sends what drawing asked for: the presses, and the drafts that open folds want.
    pub fn flush(&mut self, prw: &dyn Prw) {
        for press in std::mem::take(&mut self.outbox) {
            let (path, body) = press.request();
            self.presses
                .send(&press.id(), || prw.tool_post(path.into(), body));
        }
        for (key, name) in std::mem::take(&mut self.to_read) {
            let path = Self::draft_path(&key, &name);
            self.drafts
                .entry(Self::draft_id(&key, &name))
                .or_default()
                .ensure(|| prw.tool_read(path));
        }
    }

    /// Takes what came. True when a press went through, so the list is read again.
    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        let never = || std::sync::mpsc::channel().1;
        for feed in self.drafts.values_mut() {
            feed.poll(never);
        }
        self.needed.poll(|| prw.tool_read(NEEDED.into()));
        let done = self.presses.poll();
        let went = done.iter().any(|(_, told)| told.ok);
        for (id, told) in done.iter().filter(|(_, told)| told.ok) {
            // an ask's chat was opened: the Chat pane shows it
            if let (Some(ask), true) = (
                id.strip_prefix("needed "),
                told.body["chat"]["id"].is_string(),
            ) {
                self.opened.push(ask.to_string());
            }
            // what was written went: the boxes of that press are empty again
            self.typed.remove(&format!("{id} text"));
            self.typed.remove(&format!("{id} link"));
        }
        if went {
            self.read_needed(prw);
        }
        went
    }

    /// Whether anything is on its way, so the window keeps drawing.
    pub fn is_busy(&self) -> bool {
        self.presses.is_busy()
            || self.drafts.values().any(Feed::is_busy)
            || !self.to_read.is_empty()
    }
}
