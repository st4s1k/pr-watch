use prw_core::cli::hookpayload::HookPayload;
use prw_core::session::Kind;
use prw_store::chat::Chat;
use prw_store::store::Connection;

use crate::record::Record;

pub struct Unanswered<'a> {
    conn: &'a Connection,
    session: &'a Record,
    payload: &'a HookPayload,
}

impl<'a> Unanswered<'a> {
    pub fn new(conn: &'a Connection, session: &'a Record, payload: &'a HookPayload) -> Self {
        Self {
            conn,
            session,
            payload,
        }
    }

    pub fn owed(&self) -> Option<String> {
        if self.session.kind != Kind::Chat || self.payload.stop_active {
            return None;
        }
        let chat = Chat::for_session(self.conn, self.session.id.as_str())?;
        Chat::messages(self.conn, &chat.id, 0)
            .iter()
            .rev()
            .find(|message| message["who"] != "app")
            .is_some_and(|message| message["who"] == "you")
            .then_some(chat.id)
    }
}
