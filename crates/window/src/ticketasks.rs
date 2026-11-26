use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
use serde::Deserialize;
use std::collections::BTreeMap;

const NEEDED: &str = "/api/newticket/needed";

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NeededAnswer {
    #[serde(deserialize_with = "null_default")]
    pub asks: Vec<NeededAsk>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NeededAsk {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub story: String,
    #[serde(deserialize_with = "null_default")]
    pub what: String,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    #[serde(deserialize_with = "null_default")]
    pub say: String,
    #[serde(deserialize_with = "null_default")]
    pub again: String,
    #[serde(deserialize_with = "null_default")]
    pub from: String,
    #[serde(deserialize_with = "null_default")]
    pub line: String,
}

impl NeededAsk {
    pub fn is_open(&self) -> bool {
        self.state == "open"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Draft {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskPress {
    Question {
        key: String,
        id: String,
        text: String,
        link: String,
    },
    Decision {
        key: String,
        text: String,
        link: String,
    },
    Open {
        id: String,
        how: &'static str,
    },
    Dismiss {
        id: String,
    },
}

impl AskPress {
    pub fn id(&self) -> String {
        match self {
            AskPress::Question { key, id, .. } => format!("question {key}/{id}"),
            AskPress::Decision { key, .. } => format!("decision {key}"),
            AskPress::Open { id, .. } | AskPress::Dismiss { id } => format!("needed {id}"),
        }
    }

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

#[derive(Default)]
pub struct TicketAsks {
    pub needed: Feed<NeededAnswer>,
    drafts: BTreeMap<String, Feed<Draft>>,
    to_read: Vec<(String, String)>,
    typed: BTreeMap<String, String>,
    sent: BTreeMap<String, String>,
    refused: BTreeMap<String, String>,
    presses: Presses,
    outbox: Vec<AskPress>,
    opened: Vec<String>,
}

impl TicketAsks {
    pub fn take_opened(&mut self) -> Vec<String> {
        std::mem::take(&mut self.opened)
    }

    pub fn read_needed(&mut self, prw: &dyn Prw) {
        self.needed.reread(|| prw.tool_read(NEEDED.into()));
    }

    pub fn text(&mut self, id: &str) -> &mut String {
        self.typed.entry(id.to_string()).or_default()
    }

    pub fn text_from(&mut self, id: &str, first: &str) -> &mut String {
        self.typed
            .entry(id.to_string())
            .or_insert_with(|| first.to_string())
    }

    pub fn take_text(&mut self, id: &str) -> String {
        self.typed.remove(id).unwrap_or_default()
    }

    pub fn sent(&mut self, key: &str, text: String) {
        self.refused.remove(key);
        self.sent.insert(key.to_string(), text);
    }

    pub fn sent_for(&self, key: &str) -> Option<&str> {
        self.sent.get(key).map(String::as_str)
    }

    pub fn unsent(&mut self, key: &str, text: &str, why: String) {
        self.sent.remove(key);
        self.typed.insert(format!("answer {key}"), text.to_string());
        self.refused.insert(key.to_string(), why);
    }

    pub fn refuse(&mut self, id: &str, why: String) {
        self.refused.insert(id.to_string(), why);
    }

    pub fn clear_refusal(&mut self, id: &str) {
        self.refused.remove(id);
    }

    pub fn refused_for(&self, key: &str) -> Option<&str> {
        self.refused.get(key).map(String::as_str)
    }

    pub fn listed(&mut self) {
        self.sent.clear();
    }

    pub fn press(&mut self, press: AskPress) {
        self.outbox.push(press);
    }

    pub fn said(&self, id: &str) -> Option<&Said> {
        self.presses.said(id)
    }

    pub fn forget(&mut self, id: &str) {
        self.presses.forget(id);
    }

    pub fn is_pressing(&self, id: &str) -> bool {
        self.presses.is_flying(id)
    }

    pub fn draft(&self, key: &str, name: &str) -> Option<&Feed<Draft>> {
        self.drafts.get(&Self::draft_id(key, name))
    }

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

    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        let never = || std::sync::mpsc::channel().1;
        for feed in self.drafts.values_mut() {
            feed.poll(never);
        }
        self.needed.poll(|| prw.tool_read(NEEDED.into()));
        let done = self.presses.poll();
        let went = done.iter().any(|(_, told)| told.ok);
        for (id, told) in done.iter().filter(|(_, told)| told.ok) {
            if let (Some(ask), true) = (
                id.strip_prefix("needed "),
                told.body["chat"]["id"].is_string(),
            ) {
                self.opened.push(ask.to_string());
            }
            self.typed.remove(&format!("{id} text"));
            self.typed.remove(&format!("{id} link"));
        }
        if went {
            self.read_needed(prw);
        }
        went
    }
}
