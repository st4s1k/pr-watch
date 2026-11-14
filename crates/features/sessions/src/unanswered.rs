//! The Stop hook's check of a chat's session: a turn that ends with your message still the last of the thread is sent
//! back once, to answer in the chat. What the session prints in its own window is not seen there.
use prw_core::chat::Chat;
use prw_core::session::Kind;
use prw_core::store::Connection;
use serde_json::Value;

use crate::record::Record;

/// A session's Stop hook, looked at for a chat's unanswered message.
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

    /// Whether a chat's session ends a turn with your message last in its thread (a status line of the app does not
    /// count; any other message of the session does, `changed` and a draft too) and was not sent back already.
    pub fn owed(&self) -> bool {
        if self.session.kind != Kind::Chat || self.hook["stop_hook_active"] == true {
            return false;
        }
        Chat::messages(self.conn, &self.session.key, 0)
            .iter()
            .rev()
            .find(|message| message["who"] != "app")
            .is_some_and(|message| message["who"] == "you")
    }
}
