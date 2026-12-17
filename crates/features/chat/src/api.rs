use std::sync::Arc;

use prw_core::cli::models::Models;
use prw_core::cli::provider::Provider;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_sessions::record::Record;
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::attach::Offered;
use crate::chips::Chips;
use crate::origin::Origin;
use crate::session::{ChatSession, Typing};
use crate::spec::Spec;
use crate::undo::Undo;
use crate::widget::{Press, Widget};

#[must_use = "a closed chat's program ends only when the caller finishes this"]
pub struct Closed {
    answer: (u16, Value),
    unfinished: Option<Record>,
}

impl Closed {
    pub fn answered(self, finish: impl FnOnce(Record)) -> (u16, Value) {
        if let Some(record) = self.unfinished {
            finish(record);
        }
        self.answer
    }
}

pub struct Api<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    conn: &'a mut Db,
    now: i64,
    card: &'a str,
    chips: Option<(Arc<dyn Provider>, Arc<dyn Notifier>)>,
}

impl<'a> Api<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        conn: &'a mut Db,
        now: i64,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            conn,
            now,
            card: "",
            chips: None,
        }
    }

    #[must_use]
    pub fn with_card(self, card: &'a str) -> Self {
        Self { card, ..self }
    }

    #[must_use]
    pub fn with_chips(self, provider: Arc<dyn Provider>, notifier: Arc<dyn Notifier>) -> Self {
        Self {
            chips: Some((provider, notifier)),
            ..self
        }
    }

    fn ask_chips(&mut self, chat: &Chat, card: &str) {
        if let Some((provider, notifier)) = &self.chips {
            let provider = Arc::clone(provider);
            let notifier = Arc::clone(notifier);
            if Chips::claim(self.conn, chat) {
                Chips::spawn(
                    self.state_dir.clone(),
                    chat.id.clone(),
                    card.to_string(),
                    self.now,
                    provider,
                    notifier,
                );
            }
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

    pub fn open(&mut self, request: &Value, extra: &str) -> (u16, Value) {
        let args = &request["args"];
        if !args.is_object() {
            return Self::answer(
                400,
                "A chat opens with its args: an object, empty for a clean chat.",
            );
        }
        let known = Chat::find_open(self.conn, args).is_some();
        let chat = match Chat::open_record(self.conn, args, self.now) {
            Ok(chat) => chat,
            Err(why) => return Self::answer(500, &why.to_string()),
        };
        if !extra.is_empty() {
            Origin::keep_first(self.conn, &chat.id, extra);
            if !known || chat.state == "stopped" && ChatSession::live(self.conn, &chat).is_none() {
                let session = ChatSession::of(
                    self.state_dir,
                    self.sessions,
                    self.programs,
                    self.claude,
                    self.notifier,
                    &chat,
                )
                .with_card(self.card);
                session
                    .start(self.conn, self.now)
                    .or_log("start chat session");
            }
        }
        let chat = Chat::get(self.conn, &chat.id).unwrap_or(chat);
        if extra.is_empty() {
            self.ask_chips(&chat, self.card);
        }
        (200, json!({"ok": true, "chat": Spec::public(&chat)}))
    }

    pub fn send(&mut self, request: &Value) -> ((u16, Value), Option<Typing>) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return (missing, None),
        };
        let text = request["text"].as_str().unwrap_or("");
        let offered = Offered::of(request);
        let again = request["start"] == true;
        if text.trim().is_empty() && offered.is_empty() && !again {
            return (Self::answer(400, "There is nothing to send."), None);
        }
        let session = ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            &chat,
        )
        .with_card(self.card);
        if text.trim() == "/exit" && offered.is_empty() && !again {
            return match session.stop(self.conn, self.now) {
                Ok(()) => (self.sent(chat, &[]), None),
                Err(why) => (Self::answer(409, &why.to_string()), None),
            };
        }
        if text.trim().is_empty() && offered.is_empty() {
            return match session.ensure(self.conn, self.now) {
                Ok(_) => (self.sent(chat, &[]), None),
                Err(why) => (Self::answer(409, &why.to_string()), None),
            };
        }
        match session.store(self.conn, text, &offered, self.now) {
            Ok((stored, typing)) => (self.sent(chat, &stored), Some(typing)),
            Err(why) => (Self::answer(409, &why.to_string()), None),
        }
    }

    pub fn send_and_type(&mut self, request: &Value) -> (u16, Value) {
        let (answer, typing) = self.send(request);
        let Some(typing) = typing else {
            return answer;
        };
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let typed = ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            &chat,
        )
        .with_card(self.card)
        .type_after(self.conn, &typing, self.now);
        match typed {
            Ok(()) => {
                let added = Chat::messages(self.conn, &chat.id, typing.n - 1);
                self.sent(chat, &added)
            }
            Err(why) => Self::answer(409, &why.to_string()),
        }
    }

    fn sent(&self, chat: Chat, messages: &[Value]) -> (u16, Value) {
        let chat = Chat::get(self.conn, &chat.id).unwrap_or(chat);
        (
            200,
            json!({"ok": true, "messages": messages, "chat": Spec::public(&chat)}),
        )
    }

    pub fn widget_action(&mut self, request: &Value) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let action = &request["action"];
        let (Some(n), Some(name), Some(source)) = (
            request["n"].as_i64(),
            action["name"].as_str(),
            action["sourceComponentId"].as_str(),
        ) else {
            return Self::answer(
                400,
                "send {\"id\", \"n\", \"label\", \"key\", \"action\": {\"name\", \"sourceComponentId\", \"context\"}}",
            );
        };
        let press = Press {
            n,
            label: request["label"].as_str().unwrap_or(name),
            name,
            source,
            key: request["key"].as_str().unwrap_or(source),
            context: action["context"].clone(),
        };
        let session = ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            &chat,
        )
        .with_card(self.card);
        match Widget::new(self.conn, &chat, self.now).act(&session, press) {
            Ok(added) => (200, json!({"ok": true, "messages": added})),
            Err(why) => Self::answer(409, why.line.trim_end()),
        }
    }

    pub fn widget_close(&mut self, request: &Value) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let Some(n) = request["n"].as_i64() else {
            return Self::answer(400, "send {\"id\", \"n\"}");
        };
        match Widget::new(self.conn, &chat, self.now).close(n) {
            Ok(()) => (200, json!({"ok": true})),
            Err(why) => Self::answer(409, why.line.trim_end()),
        }
    }

    fn unfinished(&self, id: &str) -> Option<Record> {
        Chat::get(self.conn, id).and_then(|chat| {
            ChatSession::of(
                self.state_dir,
                self.sessions,
                self.programs,
                self.claude,
                self.notifier,
                &chat,
            )
            .unfinished(self.conn)
        })
    }

    fn end(&mut self, request: &Value, closes: bool) -> Closed {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => {
                return Closed {
                    answer: missing,
                    unfinished: None,
                }
            }
        };
        let id = chat.id.clone();
        let session = ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            &chat,
        );
        let done = if closes {
            session.close(self.conn, self.now)
        } else {
            session.stop(self.conn, self.now)
        };
        let answer = match done {
            Ok(()) => (
                200,
                json!({"ok": true, "chat": Spec::public(&Chat::get(self.conn, &chat.id).unwrap_or(chat))}),
            ),
            Err(why) => Self::answer(409, &why.to_string()),
        };
        Closed {
            answer,
            unfinished: self.unfinished(&id),
        }
    }

    pub fn stop(&mut self, request: &Value) -> Closed {
        self.end(request, false)
    }

    pub fn model(&mut self, request: &Value) -> (u16, Value) {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let (Some(model), Some(effort)) = (request["model"].as_str(), request["effort"].as_str())
        else {
            return Self::answer(400, "send {\"id\", \"model\", \"effort\"}");
        };
        let (cli, _) = ChatSession::model(self.state_dir, self.conn, &chat);
        let (kept_model, kept_effort) = Models::of(cli, self.state_dir).kept(model, effort);
        let refused = [(model, kept_model), (effort, kept_effort)]
            .into_iter()
            .find(|(asked, kept)| !asked.is_empty() && kept.is_empty());
        if let Some((asked, _)) = refused {
            return Self::answer(409, &format!("{asked} does not run on {}", cli.name()));
        }
        match ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            &chat,
        )
        .with_card(self.card)
        .choose(self.conn, model, effort, self.now)
        {
            Ok(()) => (
                200,
                json!({"ok": true, "chat": Spec::public(&Chat::get(self.conn, &chat.id).unwrap_or(chat))}),
            ),
            Err(why) => Self::answer(409, &why.to_string()),
        }
    }

    pub fn close(&mut self, request: &Value) -> Closed {
        self.end(request, true)
    }

    pub fn clear(&mut self, request: &Value) -> Closed {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => {
                return Closed {
                    answer: missing,
                    unfinished: None,
                }
            }
        };
        let id = chat.id.clone();
        let closed = ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            &chat,
        )
        .close(self.conn, self.now);
        let answer = match closed {
            Err(why) => Self::answer(409, &why.to_string()),
            Ok(()) => match Chat::open_record(self.conn, &json!({}), self.now) {
                Ok(clean) => {
                    self.ask_chips(&clean, "");
                    (200, json!({"ok": true, "chat": Spec::public(&clean)}))
                }
                Err(why) => Self::answer(500, &why.to_string()),
            },
        };
        Closed {
            answer,
            unfinished: self.unfinished(&id),
        }
    }

    pub fn undo(
        &mut self,
        request: &Value,
        undoer: impl FnOnce(&mut Db, &Chat, &str) -> Result<String, Undo>,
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
            Ok(said) => {
                Chat::status(self.conn, &chat.id, &format!("Undone: {said}"), self.now);
                (200, json!({"ok": true, "message": said}))
            }
            Err(why) => {
                if matches!(why, Undo::Refused(_)) {
                    Chat::mark(self.conn, &chat.id, n, "undone", json!(false));
                }
                Self::answer(409, &why.to_string())
            }
        }
    }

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

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
