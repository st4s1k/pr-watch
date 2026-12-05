use prw_core::chat::Chat;
use prw_core::session::Kind;
use prw_core::store::Connection;
use serde_json::Value;

use crate::record::Record;

pub struct Unanswered<'a> {
    conn: &'a Connection,
    session: &'a Record,
    hook: &'a Value,
}

impl<'a> Unanswered<'a> {
    pub fn new(conn: &'a Connection, session: &'a Record, hook: &'a Value) -> Self {
        Self {
            conn,
            session,
            hook,
        }
    }

    pub fn owed(&self) -> Option<String> {
        if self.session.kind != Kind::Chat
            || self.hook["stop_hook_active"] == true
            || self.hook["continuationActive"] == true
        {
            return None;
        }
        let chat = Chat::for_session(self.conn, &self.session.id)?;
        Chat::messages(self.conn, &chat.id, 0)
            .iter()
            .rev()
            .find(|message| message["who"] != "app")
            .is_some_and(|message| message["who"] == "you")
            .then_some(chat.id)
    }
}
