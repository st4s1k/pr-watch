use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::query::Query;
use crate::rowactions::RowAction;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

const AGAIN: f64 = 30.0;

pub const NEW_MESSAGES: &str = "Chat, new messages";

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketChat {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub waits: bool,
    #[serde(deserialize_with = "null_default")]
    pub unread: bool,
}

#[derive(Default)]
pub struct TicketChats {
    chats: BTreeMap<String, TicketChat>,
    reading: Option<Receiver<Told>>,
    read_for: String,
    read_at: Option<f64>,
}

impl TicketChats {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn of(&self, key: &str) -> Option<&TicketChat> {
        self.chats.get(key)
    }

    pub fn refresh(&mut self) {
        self.read_at = None;
    }

    pub fn label(&self, actions: &mut [RowAction], key: &str) {
        if !self.of(key).is_some_and(|chat| chat.unread) {
            return;
        }
        for action in actions.iter_mut().filter(|action| action.is_chat()) {
            action.label = NEW_MESSAGES;
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool, asked: &str) {
        if let Some(receiver) = &self.reading {
            let told = match receiver.try_recv() {
                Ok(told) => Some(told),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Told::failed(String::new())),
            };
            if let Some(told) = told {
                self.reading = None;
                self.took(&told);
            }
        }
        if !shown {
            return;
        }
        let due = self.read_at.is_none_or(|at| now - at >= AGAIN) || asked != self.read_for;
        if !asked.is_empty() && self.reading.is_none() && due {
            self.read_for = asked.to_string();
            self.read_at = Some(now);
            let path = format!("/api/ticketchat?keys={}", Query::encoded(asked));
            self.reading = Some(prw.tool_read(path));
        }
    }

    fn took(&mut self, told: &Told) {
        if !told.ok {
            return;
        }
        if let Ok(chats) = told.read::<BTreeMap<String, TicketChat>>("chats") {
            self.chats = chats;
        }
    }
}
