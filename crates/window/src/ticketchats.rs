use crate::prw::Prw;
use crate::reading::Reading;
use crate::rowactions::RowAction;
pub use prw_answers::chat::{TicketChat, TicketChatsAnswer};
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

const AGAIN: f64 = 30.0;

#[derive(Default)]
pub struct TicketChats {
    chats: BTreeMap<String, TicketChat>,
    looked: BTreeMap<String, i64>,
    reading: Option<Receiver<Result<TicketChatsAnswer, String>>>,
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
            if let Some(outcome) = Reading::<Result<TicketChatsAnswer, String>>::recv_raw(receiver)
            {
                self.reading = None;
                if let Some(Ok(answer)) = outcome {
                    if answer.ok {
                        self.chats = answer.chats;
                    }
                }
            }
        }
        if !shown {
            return;
        }
        let due = self.read_at.is_none_or(|at| now - at >= AGAIN) || asked != self.read_for;
        if !asked.is_empty() && self.reading.is_none() && due {
            self.read_for = asked.to_string();
            self.read_at = Some(now);
            let keys = asked
                .split(',')
                .filter(|key| !key.is_empty())
                .map(str::to_string)
                .collect();
            self.reading = Some(prw.ticket_chats(keys));
        }
    }
}
