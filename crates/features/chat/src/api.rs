use std::sync::Arc;

use prw_core::cli::models::Models;
use prw_core::cli::provider::Provider;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_sessions::lane::{Direct, Lane};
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
use crate::Error;

type Answer = (u16, Value);

#[must_use = "a closed chat's program ends only when the caller finishes this"]
pub struct Closed {
    answer: Answer,
    ended: Option<Record>,
}

impl Closed {
    pub fn answered(self, finish: impl FnOnce(Record)) -> Answer {
        if let Some(record) = self.ended {
            finish(record);
        }
        self.answer
    }
}

pub struct Api<'a, L: Lane = Direct<'a>> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    lane: L,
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
        Self::over(
            Direct::on(conn),
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            now,
        )
    }

    pub fn open_plain(conn: &mut Db, request: &Value, now: i64) -> Answer {
        let args = match Self::args_of(request) {
            Ok(args) => args,
            Err(refused) => return refused,
        };
        match Self::opened(conn, &args, "", now) {
            Ok((_, chat)) => (200, json!({"ok": true, "chat": Spec::public(&chat)})),
            Err(why) => Self::answer(500, &why.to_string()),
        }
    }

    pub fn widget_close_plain(conn: &mut Db, request: &Value, now: i64) -> Answer {
        let chat = match Self::chat_in(conn, request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let Some(n) = request["n"].as_i64() else {
            return Self::answer(400, "send {\"id\", \"n\"}");
        };
        match Widget::new(conn, &chat, now).close(n) {
            Ok(()) => (200, json!({"ok": true})),
            Err(why) => Self::answer(409, why.line.trim_end()),
        }
    }

    pub fn seen_plain(conn: &mut Db, request: &Value) -> Answer {
        let chat = match Self::chat_in(conn, request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        match request["n"].as_i64().filter(|n| *n >= 0) {
            Some(n) => match Chat::see(conn, &chat.id, n) {
                Ok(seen) => (200, json!({"ok": true, "seen": seen})),
                Err(why) => Self::answer(500, &why.to_string()),
            },
            None => Self::answer(400, "send {\"id\", \"n\"}"),
        }
    }
}

impl<'a, L: Lane> Api<'a, L> {
    pub fn over(
        lane: L,
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        now: i64,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            lane,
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

    fn session<'s>(&'s self, chat: &'s Chat) -> ChatSession<'s> {
        ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            chat,
        )
        .with_card(self.card)
    }

    fn look<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Answer> {
        self.lane
            .read(job)
            .map_err(|why| Self::answer(500, &why.to_string()))
    }

    fn change<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Answer> {
        self.lane
            .write(job)
            .map_err(|why| Self::answer(500, &why.to_string()))
    }

    fn ask_chips(&self, chat: &Chat, card: &str) {
        let Some((provider, notifier)) = &self.chips else {
            return;
        };
        let claimed = chat.clone();
        if self
            .lane
            .write(move |conn| Chips::claim(conn, &claimed))
            .unwrap_or(false)
        {
            Chips::spawn(
                self.state_dir.clone(),
                chat.id.clone(),
                card.to_string(),
                self.now,
                Arc::clone(provider),
                Arc::clone(notifier),
            );
        }
    }

    fn answer(status: u16, message: &str) -> Answer {
        (status, json!({"ok": false, "message": message}))
    }

    fn not_there() -> Answer {
        Self::answer(404, "That chat is not there.")
    }

    fn chat_in(conn: &Db, request: &Value) -> Result<Chat, Answer> {
        Chat::get(conn, request["id"].as_str().unwrap_or("")).ok_or_else(Self::not_there)
    }

    fn chat_of(&self, request: &Value) -> Result<Chat, Answer> {
        self.look(|conn| Chat::get(conn, request["id"].as_str().unwrap_or("")))?
            .ok_or_else(Self::not_there)
    }

    fn args_of(request: &Value) -> Result<Value, Answer> {
        let args = request["args"].clone();
        if args.is_object() {
            return Ok(args);
        }
        Err(Self::answer(
            400,
            "A chat opens with its args: an object, empty for a clean chat.",
        ))
    }

    fn opened(conn: &mut Db, args: &Value, extra: &str, now: i64) -> Result<(bool, Chat), Error> {
        let known = Chat::find_open(conn, args).is_some();
        let chat = Chat::open_record(conn, args, now)?;
        if !extra.is_empty() {
            Origin::keep_first(conn, &chat.id, extra);
        }
        Ok((known, chat))
    }

    pub fn open(&mut self, request: &Value, extra: &str) -> Answer {
        let args = match Self::args_of(request) {
            Ok(args) => args,
            Err(refused) => return refused,
        };
        let (now, kept) = (self.now, extra.to_string());
        let (known, chat) = match self.change(move |conn| Self::opened(conn, &args, &kept, now)) {
            Ok(Ok(opened)) => opened,
            Ok(Err(why)) => return Self::answer(500, &why.to_string()),
            Err(refused) => return refused,
        };
        if !extra.is_empty() && (!known || self.stopped_and_down(&chat)) {
            self.session(&chat)
                .start(&self.lane, now)
                .or_log("start chat session");
        }
        let chat = self
            .look(|conn| Chat::get(conn, &chat.id))
            .ok()
            .flatten()
            .unwrap_or(chat);
        if extra.is_empty() {
            self.ask_chips(&chat, self.card);
        }
        (200, json!({"ok": true, "chat": Spec::public(&chat)}))
    }

    fn stopped_and_down(&self, chat: &Chat) -> bool {
        chat.state == "stopped"
            && self
                .look(|conn| ChatSession::live(conn, chat).is_none())
                .unwrap_or(false)
    }

    pub fn send(&mut self, request: &Value) -> (Answer, Option<Typing>) {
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
        let now = self.now;
        if text.trim() == "/exit" && offered.is_empty() && !again {
            let stopped = self.change({
                let chat = chat.clone();
                move |conn| ChatSession::stop(conn, &chat, now)
            });
            return (self.sent_after(chat, stopped, &[]), None);
        }
        if text.trim().is_empty() && offered.is_empty() {
            let ensured = self.session(&chat).ensure(&self.lane, now).map(|_| ());
            return (self.sent_after(chat, Ok(ensured), &[]), None);
        }
        let (state_dir, id, said, body) = (
            self.state_dir.clone(),
            chat.id.clone(),
            text.to_string(),
            request.clone(),
        );
        let stored = self.change(move |conn| {
            ChatSession::store(conn, &state_dir, &id, &said, &Offered::of(&body), now)
        });
        match stored {
            Ok(Ok((stored, typing))) => (self.sent(chat, &stored), Some(typing)),
            Ok(Err(why)) => (Self::answer(409, &why.to_string()), None),
            Err(refused) => (refused, None),
        }
    }

    fn sent_after(
        &self,
        chat: Chat,
        done: Result<Result<(), Error>, Answer>,
        said: &[Value],
    ) -> Answer {
        match done {
            Ok(Ok(())) => self.sent(chat, said),
            Ok(Err(why)) => Self::answer(409, &why.to_string()),
            Err(refused) => refused,
        }
    }

    pub fn send_and_type(&mut self, request: &Value) -> Answer {
        let (answer, typing) = self.send(request);
        let Some(typing) = typing else {
            return answer;
        };
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        match self
            .session(&chat)
            .type_after(&self.lane, &typing, self.now)
        {
            Ok(()) => {
                let added = self
                    .look(|conn| Chat::messages(conn, &chat.id, typing.n - 1))
                    .unwrap_or_default();
                self.sent(chat, &added)
            }
            Err(why) => Self::answer(409, &why.to_string()),
        }
    }

    fn sent(&self, chat: Chat, messages: &[Value]) -> Answer {
        let chat = self
            .look(|conn| Chat::get(conn, &chat.id))
            .ok()
            .flatten()
            .unwrap_or(chat);
        (
            200,
            json!({"ok": true, "messages": messages, "chat": Spec::public(&chat)}),
        )
    }

    pub fn seen(&mut self, request: &Value) -> Answer {
        let body = request.clone();
        self.change(move |conn| Api::<Direct>::seen_plain(conn, &body))
            .unwrap_or_else(|refused| refused)
    }

    pub fn widget_close(&mut self, request: &Value) -> Answer {
        let (body, now) = (request.clone(), self.now);
        self.change(move |conn| Api::<Direct>::widget_close_plain(conn, &body, now))
            .unwrap_or_else(|refused| refused)
    }

    pub fn widget_action(&mut self, request: &Value) -> Answer {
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
        match Widget::act(&self.lane, &self.session(&chat), &chat, self.now, press) {
            Ok(added) => (200, json!({"ok": true, "messages": added})),
            Err(why) => Self::answer(409, why.line.trim_end()),
        }
    }

    fn end(&mut self, request: &Value, closes: bool) -> Closed {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return Self::closed(missing, None),
        };
        let (now, kept) = (self.now, chat.clone());
        let done = self.change(move |conn| {
            if closes {
                ChatSession::close(conn, &kept, now)
            } else {
                ChatSession::stop(conn, &kept, now)
            }
        });
        let answer = match done {
            Ok(Ok(())) => self.chat_answer(chat.clone()),
            Ok(Err(why)) => Self::answer(409, &why.to_string()),
            Err(refused) => refused,
        };
        let ended = self.ended_of(&chat.id);
        Self::closed(answer, ended)
    }

    fn closed(answer: Answer, ended: Option<Record>) -> Closed {
        Closed { answer, ended }
    }

    fn ended_of(&self, id: &str) -> Option<Record> {
        self.look(|conn| {
            let chat = Chat::get(conn, id)?;
            self.session(&chat).unfinished(conn)
        })
        .ok()
        .flatten()
    }

    fn chat_answer(&self, chat: Chat) -> Answer {
        let chat = self
            .look(|conn| Chat::get(conn, &chat.id))
            .ok()
            .flatten()
            .unwrap_or(chat);
        (200, json!({"ok": true, "chat": Spec::public(&chat)}))
    }

    pub fn stop(&mut self, request: &Value) -> Closed {
        self.end(request, false)
    }

    pub fn model(&mut self, request: &Value) -> Answer {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let (Some(model), Some(effort)) = (request["model"].as_str(), request["effort"].as_str())
        else {
            return Self::answer(400, "send {\"id\", \"model\", \"effort\"}");
        };
        let chosen = self.look(|conn| {
            let (cli, _) = ChatSession::model(self.state_dir, conn, &chat);
            let (kept_model, kept_effort) = Models::of(cli, self.state_dir).kept(model, effort);
            let refused = [(model, kept_model), (effort, kept_effort)]
                .into_iter()
                .find(|(asked, kept)| !asked.is_empty() && kept.is_empty());
            refused.map(|(asked, _)| format!("{asked} does not run on {}", cli.name()))
        });
        match chosen {
            Err(broke) => return broke,
            Ok(Some(refused)) => return Self::answer(409, &refused),
            Ok(None) => {}
        }
        match self
            .session(&chat)
            .choose(&self.lane, model, effort, self.now)
        {
            Ok(()) => self.chat_answer(chat),
            Err(why) => Self::answer(409, &why.to_string()),
        }
    }

    pub fn close(&mut self, request: &Value) -> Closed {
        self.end(request, true)
    }

    pub fn clear(&mut self, request: &Value) -> Closed {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return Self::closed(missing, None),
        };
        let (now, kept) = (self.now, chat.clone());
        let closed = self.change(move |conn| ChatSession::close(conn, &kept, now));
        let answer = match closed {
            Ok(Err(why)) => Self::answer(409, &why.to_string()),
            Err(refused) => refused,
            Ok(Ok(())) => match self.change(move |conn| Chat::open_record(conn, &json!({}), now)) {
                Ok(Ok(clean)) => {
                    self.ask_chips(&clean, "");
                    (200, json!({"ok": true, "chat": Spec::public(&clean)}))
                }
                Ok(Err(why)) => Self::answer(500, &why.to_string()),
                Err(refused) => refused,
            },
        };
        let ended = self.ended_of(&chat.id);
        Self::closed(answer, ended)
    }

    pub fn undo(
        &mut self,
        request: &Value,
        undoer: impl FnOnce(&L, &Chat, &str) -> Result<String, Undo>,
    ) -> Answer {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let Some(n) = request["n"].as_i64() else {
            return Self::answer(400, "send {\"id\", \"n\"}");
        };
        let id = chat.id.clone();
        let claimed = match self.change(move |conn| Chat::claim_undo(conn, &id, n)) {
            Ok(Some(token)) => token,
            Ok(None) => {
                return Self::answer(409, "That change cannot be undone, or was undone already.")
            }
            Err(refused) => return refused,
        };
        let (id, now) = (chat.id.clone(), self.now);
        match undoer(&self.lane, &chat, &claimed) {
            Ok(said) => {
                let line = format!("Undone: {said}");
                self.lane
                    .write(move |conn| Chat::status(conn, &id, &line, now))
                    .or_log("chat undone line");
                (200, json!({"ok": true, "message": said}))
            }
            Err(why) => {
                if matches!(why, Undo::Refused(_)) {
                    self.lane
                        .write(move |conn| Chat::mark(conn, &id, n, "undone", json!(false)))
                        .or_log("chat undone mark");
                }
                Self::answer(409, &why.to_string())
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
