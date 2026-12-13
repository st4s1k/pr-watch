use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
use egui_commonmark::CommonMarkCache;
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
    pub at: i64,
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
    Open { id: String, how: &'static str },
    Dismiss { id: String },
}

impl AskPress {
    pub fn id(&self) -> String {
        match self {
            AskPress::Open { id, .. } | AskPress::Dismiss { id } => format!("needed {id}"),
        }
    }

    fn request(&self) -> (&'static str, serde_json::Value) {
        use serde_json::json;
        match self {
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
    presses: Presses,
    outbox: Vec<AskPress>,
    opened: Vec<String>,
    markdown: CommonMarkCache,
}

impl TicketAsks {
    pub fn take_opened(&mut self) -> Vec<String> {
        std::mem::take(&mut self.opened)
    }

    pub fn open_chat(&mut self, ask: String) {
        self.opened.push(ask);
    }

    pub fn read_needed(&mut self, prw: &dyn Prw) {
        self.needed.reread(|| prw.tool_read(NEEDED.into()));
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

    pub fn markdown_cache(&mut self) -> &mut CommonMarkCache {
        &mut self.markdown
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
                    format!("%{:02X}", u32::from(c).to_le_bytes()[0])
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
                self.open_chat(ask.to_string());
            }
        }
        if went {
            self.read_needed(prw);
        }
        went
    }
}
