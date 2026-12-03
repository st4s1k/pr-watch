use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::query::Query;
use crate::rowactions::RowAction;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

const AGAIN: f64 = 30.0;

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
    #[serde(deserialize_with = "null_default")]
    pub last: i64,
}

#[derive(Default)]
pub struct TicketChats {
    chats: BTreeMap<String, TicketChat>,
    looked: BTreeMap<String, i64>,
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

    pub fn look(&mut self, key: &str) {
        if let Some(chat) = self.chats.get(key) {
            self.looked.insert(key.to_string(), chat.last);
        }
    }

    pub fn unread(&self, key: &str) -> bool {
        self.of(key)
            .filter(|chat| chat.unread)
            .is_some_and(|chat| self.looked.get(key) != Some(&chat.last))
    }

    pub fn mark(&self, actions: &mut [RowAction], key: &str) {
        if self.unread(key) {
            actions.iter_mut().for_each(RowAction::unread);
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
