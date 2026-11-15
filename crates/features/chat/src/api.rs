//! The page's chat addresses as functions of the db: each answers (status, body). The routes in prw-serve call them.

use prw_core::chat::{Chat, ENDED};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::attach::Offered;
use crate::session::ChatSession;
use crate::spec::Spec;

/// The chat addresses of one request: the state folder, the db and the time it came.
pub struct Api<'a> {
    state_dir: &'a StateDir,
    conn: &'a mut Connection,
    now: i64,
}

impl<'a> Api<'a> {
    pub fn new(state_dir: &'a StateDir, conn: &'a mut Connection, now: i64) -> Self {
        Self {
            state_dir,
            conn,
            now,
        }
    }

    fn answer(status: u16, message: &str) -> (u16, Value) {
        (status, json!({"ok": false, "message": message}))
    }

    fn not_there() -> (u16, Value) {
        Self::answer(404, "That chat is not there.")
    }

    fn chat_of(&self, request: &Value) -> Result<Chat, (u16, Value)> {
        Chat::get(self.conn, request["id"].as_str().unwrap_or("")).ok_or_else(Self::not_there)
    }

    /// `POST /api/chat/open {"spec", "args"}`: the chat of that use, opened (the one open already when there is one).
    /// The New ticket chat starts its session with it, `extra` being its first message's own words; the Ticket chat is
    /// a record only, and your message starts its session.
    pub fn open(&mut self, request: &Value, extra: &str) -> (u16, Value) {
        let name = request["spec"].as_str().unwrap_or("");
        let args = &request["args"];
        if Spec::of(name).is_none() || !args.is_object() {
            return Self::answer(400, &format!("No chat is called {name:?}."));
        }
        let known = Chat::find_open(self.conn, name, args).is_some();
        let chat = match Chat::open_record(self.conn, name, args, self.now) {
            Ok(chat) => chat,
            Err(why) => return Self::answer(500, &why.to_string()),
        };
        let starts = Spec::of(name).is_some_and(|spec| spec.ends_with_session);
        if starts
            && (!known || chat.state == "stopped" && ChatSession::live(self.conn, &chat).is_none())
        {
            let _ = ChatSession::of(self.state_dir, &chat).start(self.conn, extra, self.now);
        }
        let chat = Chat::get(self.conn, &chat.id).unwrap_or(chat);
        (200, json!({"ok": true, "chat": Spec::public(&chat)}))
    }

    /// `POST /api/chat/send {"id", "text", "texts": [{"name", "text"}], "files": [{"name", "b64"}], "start"}`: your
    /// message with the texts and files sent along; the session starts first when it has none.
    pub fn send(&mut self, request: &Value) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let text = request["text"].as_str().unwrap_or("");
        let offered = Offered::of(request);
        let again = request["start"] == true;
        if chat.state == ENDED || (text.trim().is_empty() && offered.is_empty() && !again) {
            return Self::answer(400, "There is nothing to send, or the chat has ended.");
        }
        let session = ChatSession::of(self.state_dir, &chat);
        // start: its session starts again, and what could not go before
        if text.trim().is_empty() && offered.is_empty() {
            return match session.ensure(self.conn, self.now) {
                Ok(_) => (
                    200,
                    json!({"ok": true, "messages": [], "chat": Spec::public(&Chat::get(self.conn, &chat.id).unwrap_or(chat))}),
                ),
                Err(why) => Self::answer(409, &why.to_string()),
            };
        }
        match session.send(self.conn, text, &offered, self.now) {
            Ok(added) => {
                let chat = Chat::get(self.conn, &chat.id).unwrap_or(chat);
                (
                    200,
                    json!({"ok": true, "messages": added, "chat": Spec::public(&chat)}),
                )
            }
            Err(why) => Self::answer(409, &why.to_string()),
        }
    }

    /// `POST /api/chat/stop {"id"}`: its session ends, the chat stays.
    pub fn stop(&mut self, request: &Value) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        match ChatSession::of(self.state_dir, &chat).stop(self.conn, self.now) {
            Ok(()) => (
                200,
                json!({"ok": true, "chat": Spec::public(&Chat::get(self.conn, &chat.id).unwrap_or(chat))}),
            ),
            Err(why) => Self::answer(409, &why.to_string()),
        }
    }

    /// `POST /api/chat/close {"id"}`: the chat ends, the thread kept.
    pub fn close(&mut self, request: &Value) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        match ChatSession::of(self.state_dir, &chat).close(self.conn, self.now) {
            Ok(()) => (
                200,
                json!({"ok": true, "chat": Spec::public(&Chat::get(self.conn, &chat.id).unwrap_or(chat))}),
            ),
            Err(why) => Self::answer(409, &why.to_string()),
        }
    }

    /// `POST /api/chat/undo {"id", "n"}`: Undo on message n, by what the use does (`undoer(chat, token)`: what it
    /// undid).
    pub fn undo(
        &mut self,
        request: &Value,
        undoer: impl FnOnce(&mut Connection, &Chat, &str) -> Option<String>,
    ) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let Some(n) = request["n"].as_i64() else {
            return Self::answer(400, "send {\"id\", \"n\"}");
        };
        let Some(token) = Chat::claim_undo(self.conn, &chat.id, n) else {
            return Self::answer(409, "That change cannot be undone, or was undone already.");
        };
        match undoer(self.conn, &chat, &token) {
            Some(said) => {
                Chat::status(self.conn, &chat.id, &format!("Undone: {said}"), self.now);
                (200, json!({"ok": true, "message": said}))
            }
            None => Self::answer(409, "That change cannot be undone any more."),
        }
    }

    /// `POST /api/chat/seen {"id", "n"}`: you have read up to message n; it only rises.
    pub fn seen(&mut self, request: &Value) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        match request["n"].as_i64().filter(|n| *n >= 0) {
            Some(n) => match Chat::see(self.conn, &chat.id, n) {
                Ok(seen) => (200, json!({"ok": true, "seen": seen})),
                Err(why) => Self::answer(500, &why.to_string()),
            },
            None => Self::answer(400, "send {\"id\", \"n\"}"),
        }
    }
}
