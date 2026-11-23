// What a ticket's Chat button shows: whether the ticket has a chat and whether its session wrote since you last looked, from
// `GET /api/ticketchat?keys=` (at most every 30 seconds while My tickets shows, the page's own pace). A row's Chat opens the ticket's
// chat in the Chat pane; with new words it reads "Chat, new messages". `prw` works out what each ticket's chat says.
use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::query::Query;
use crate::rowactions::{Does, RowAction, Show};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Seconds between two reads of the same tickets.
const AGAIN: f64 = 30.0;

/// The words of a Chat button that has something new.
pub const NEW_MESSAGES: &str = "Chat, new messages";

/// What `prw` says of one ticket's chat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TicketChat {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    /// Its session runs.
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    /// The chat's last line, or the ask that waits for you.
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub waits: bool,
    /// The session said something since you looked.
    #[serde(deserialize_with = "null_default")]
    pub unread: bool,
}

/// The chats of the tickets of the list, as last read.
#[derive(Default)]
pub struct TicketChats {
    chats: BTreeMap<String, TicketChat>,
    /// The keys last asked, and the read in flight.
    reading: Option<(String, Receiver<Told>)>,
    read_for: String,
    read_at: Option<f64>,
}

impl TicketChats {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The chat of the ticket `key`, when it has one.
    pub fn of(&self, key: &str) -> Option<&TicketChat> {
        self.chats.get(key)
    }

    /// The buttons are read again at the next poll: the chat was opened, so what you have seen changed.
    pub fn refresh(&mut self) {
        self.read_at = None;
    }

    /// A row's Chat button says it has new words, when it has.
    pub fn label(&self, actions: &mut [RowAction], key: &str) {
        if !self.of(key).is_some_and(|chat| chat.unread) {
            return;
        }
        for action in actions {
            if action.does == Does::Show(Show::Chat(key.to_string())) {
                action.label = NEW_MESSAGES.into();
            }
        }
    }

    /// Takes the answer that has come, and reads the chats of `keys` while My tickets shows (`shown`): at once for other keys, else
    /// when the last read is 30 seconds old.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool, keys: &[String]) {
        if let Some((_, receiver)) = &self.reading {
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
        let asked = keys.join(",");
        let due = self.read_at.is_none_or(|at| now - at >= AGAIN) || asked != self.read_for;
        if shown && !asked.is_empty() && self.reading.is_none() && due {
            self.read_for = asked.clone();
            self.read_at = Some(now);
            let path = format!("/api/ticketchat?keys={}", Query::encoded(&asked));
            self.reading = Some((asked, prw.tool_read(path)));
        }
    }

    /// An answer that does not read keeps what was known.
    fn took(&mut self, told: &Told) {
        if !told.ok {
            return;
        }
        if let Ok(chats) = told.read::<BTreeMap<String, TicketChat>>("chats") {
            self.chats = chats;
        }
    }
}
