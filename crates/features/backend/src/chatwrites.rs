use std::sync::Arc;

use prw_chat::api::Api;
use prw_chat::chips::Chips;
use prw_newticket::api::NewTicketApi;
use prw_store::chat::Chat;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_store::DbChange;
use prw_tickets::CommentSeen;
use prw_types::clock;
use serde_json::Value;

pub(crate) struct ChatOpened {
    pub body: Value,
    pub registry: Arc<Registry>,
}

impl DbChange for ChatOpened {
    type Answer = ((u16, Value), Option<String>);

    fn apply(self, db: &mut Db) -> Self::Answer {
        let now = clock::now();
        let opened = Api::open_plain(db, &self.body, now);
        let chat = opened.1["chat"]["id"]
            .as_str()
            .and_then(|id| Chat::get(db, id));
        if let Some((id, key)) = chat
            .as_ref()
            .and_then(|chat| Some((&chat.id, chat.ticket()?)))
        {
            CommentSeen {
                reg: &self.registry,
                key,
                now,
            }
            .into_chat(db, id);
        }
        let need_chips = chat
            .as_ref()
            .filter(|chat| Chips::claim(db, chat))
            .map(|chat| chat.id.clone());
        (opened, need_chips)
    }
}

pub(crate) struct ChipsClaimed {
    pub id: String,
}

impl DbChange for ChipsClaimed {
    type Answer = Option<String>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Chat::get(db, &self.id)
            .filter(|chat| Chips::claim(db, chat))
            .map(|chat| chat.id)
    }
}

pub(crate) struct ChipsKept {
    pub id: String,
    pub lines: Vec<String>,
}

impl DbChange for ChipsKept {
    type Answer = bool;

    fn apply(self, db: &mut Db) -> bool {
        Chips::keep(db, &self.id, &self.lines, clock::now())
    }
}

pub(crate) enum Plain {
    WidgetClose,
    Seen,
    Unlink,
    Title,
    Discard,
    Dismiss,
}

pub(crate) struct ChatWrite {
    pub plain: Plain,
    pub body: Value,
}

impl DbChange for ChatWrite {
    type Answer = (u16, Value);

    fn apply(self, db: &mut Db) -> Self::Answer {
        let (body, now) = (&self.body, clock::now());
        match self.plain {
            Plain::WidgetClose => Api::widget_close_plain(db, body, now),
            Plain::Seen => Api::seen_plain(db, body),
            Plain::Unlink => NewTicketApi::unlink(db, body),
            Plain::Title => NewTicketApi::title(db, body, now),
            Plain::Discard => NewTicketApi::discard(db, body, now),
            Plain::Dismiss => NewTicketApi::dismiss(db, body),
        }
    }
}
