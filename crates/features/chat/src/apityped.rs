use prw_answers::chat::{ChatPressOutcome, ChatSend, WidgetAction};
use prw_answers::refusal::Refusal;
use prw_core::cli::models::Models;
use prw_core::log::OrLog;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::record::Record;
use prw_store::chat::Chat;
use prw_store::store::Db;
use serde_json::{json, Value};

use crate::api::{Api, Closed};
use crate::attach::Offered;
use crate::session::{ChatSession, Typing};
use crate::spec::Spec;
use crate::undo::Undo;
use crate::widget::{Press, Widget};
use crate::Error;

#[must_use = "a closed chat's program ends only when the caller finishes this"]
pub struct ClosedTyped {
    outcome: Result<ChatPressOutcome, Refusal>,
    ended: Option<Record>,
}

impl ClosedTyped {
    pub fn answered(self, finish: impl FnOnce(Record)) -> Result<ChatPressOutcome, Refusal> {
        if let Some(record) = self.ended {
            finish(record);
        }
        self.outcome
    }

    pub(crate) fn into_closed(self) -> Closed {
        Closed::from_typed(PlainApi::outcome_answer(self.outcome), self.ended)
    }

    fn err(refusal: Refusal) -> Self {
        Self {
            outcome: Err(refusal),
            ended: None,
        }
    }
}

pub struct PlainApi;

impl PlainApi {
    pub fn open_typed(conn: &mut Db, args: &Value, now: i64) -> Result<ChatPressOutcome, Refusal> {
        if !args.is_object() {
            return Err(Refusal::bad_input(
                "A chat opens with its args: an object, empty for a clean chat.",
            ));
        }
        match Api::<Direct>::opened(conn, args, "", now) {
            Ok((_, chat)) => Ok(Self::chat_outcome(&chat)),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    pub fn widget_close_typed(
        conn: &mut Db,
        id: &str,
        n: i64,
        now: i64,
    ) -> Result<ChatPressOutcome, Refusal> {
        let chat = Self::chat_by_id_in(conn, id)?;
        match Widget::new(conn, &chat, now).close(n) {
            Ok(()) => Ok(Self::ok_outcome()),
            Err(why) => Err(Refusal::conflict(why.line.trim_end())),
        }
    }

    pub fn seen_typed(conn: &mut Db, id: &str, n: i64) -> Result<ChatPressOutcome, Refusal> {
        let chat = Self::chat_by_id_in(conn, id)?;
        if n < 0 {
            return Err(Refusal::bad_input("send {\"id\", \"n\"}"));
        }
        match Chat::see(conn, &chat.id, n) {
            Ok(seen) => Ok(Self::seen_outcome(seen)),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    pub(crate) fn outcome_answer(result: Result<ChatPressOutcome, Refusal>) -> (u16, Value) {
        match result {
            Ok(outcome) => (200, outcome.raw),
            Err(refusal) => (
                refusal.kind.code(),
                json!({"ok": false, "message": refusal.words}),
            ),
        }
    }

    fn not_there_refusal() -> Refusal {
        Refusal::not_found("That chat is not there.")
    }

    fn chat_by_id_in(conn: &Db, id: &str) -> Result<Chat, Refusal> {
        Chat::get(conn, id).ok_or_else(Self::not_there_refusal)
    }

    fn ok_outcome() -> ChatPressOutcome {
        ChatPressOutcome {
            raw: json!({"ok": true}),
            ..ChatPressOutcome::default()
        }
    }

    fn chat_outcome(chat: &Chat) -> ChatPressOutcome {
        ChatPressOutcome {
            chat_id: Some(chat.id.clone()),
            raw: json!({"ok": true, "chat": Spec::public(chat)}),
            ..ChatPressOutcome::default()
        }
    }

    fn seen_outcome(seen: i64) -> ChatPressOutcome {
        ChatPressOutcome {
            seen: Some(seen),
            raw: json!({"ok": true, "seen": seen}),
            ..ChatPressOutcome::default()
        }
    }

    fn undo_outcome(message: String) -> ChatPressOutcome {
        ChatPressOutcome {
            raw: json!({"ok": true, "message": message}),
            message,
            ..ChatPressOutcome::default()
        }
    }

    fn widget_outcome(added: &[Value]) -> ChatPressOutcome {
        ChatPressOutcome {
            stored_n: added.first().and_then(|one| one["n"].as_i64()),
            raw: json!({"ok": true, "messages": added}),
            ..ChatPressOutcome::default()
        }
    }
}

pub struct TypedApi<'a, 'b, L: Lane = Direct<'a>>(pub &'b mut Api<'a, L>);

impl<L: Lane> TypedApi<'_, '_, L> {
    fn chat_by_id(&self, id: &str) -> Result<Chat, Refusal> {
        self.0
            .look_typed(|conn| Chat::get(conn, id))?
            .ok_or_else(PlainApi::not_there_refusal)
    }

    fn messages_outcome(&self, chat: Chat, messages: &[Value]) -> ChatPressOutcome {
        let chat = self
            .0
            .look_typed(|conn| Chat::get(conn, &chat.id))
            .ok()
            .flatten()
            .unwrap_or(chat);
        ChatPressOutcome {
            chat_id: Some(chat.id.clone()),
            stored_n: messages.first().and_then(|one| one["n"].as_i64()),
            raw: json!({"ok": true, "messages": messages, "chat": Spec::public(&chat)}),
            ..ChatPressOutcome::default()
        }
    }

    fn reloaded_chat_outcome(&self, chat: Chat) -> ChatPressOutcome {
        let chat = self
            .0
            .look_typed(|conn| Chat::get(conn, &chat.id))
            .ok()
            .flatten()
            .unwrap_or(chat);
        PlainApi::chat_outcome(&chat)
    }

    pub fn open_typed(&mut self, args: &Value, extra: &str) -> Result<ChatPressOutcome, Refusal> {
        if !args.is_object() {
            return Err(Refusal::bad_input(
                "A chat opens with its args: an object, empty for a clean chat.",
            ));
        }
        let (args_owned, now, kept) = (args.clone(), self.0.now, extra.to_string());
        let (known, chat) = match self
            .0
            .change_typed(move |conn| Api::<Direct>::opened(conn, &args_owned, &kept, now))
        {
            Ok(Ok(opened)) => opened,
            Ok(Err(why)) => return Err(Refusal::failed(why.to_string())),
            Err(refused) => return Err(refused),
        };
        if !extra.is_empty() && (!known || self.0.stopped_and_down(&chat)) {
            self.0
                .session(&chat)
                .start(&self.0.lane, now)
                .or_log("start chat session");
        }
        let outcome = self.reloaded_chat_outcome(chat.clone());
        if extra.is_empty() {
            self.0.ask_chips(&chat, self.0.card);
        }
        Ok(outcome)
    }

    pub fn send_typed(
        &mut self,
        id: &str,
        send: &ChatSend,
    ) -> (Result<ChatPressOutcome, Refusal>, Option<Typing>) {
        let chat = match self.chat_by_id(id) {
            Ok(chat) => chat,
            Err(missing) => return (Err(missing), None),
        };
        let text = send.text.as_str();
        let offered = Offered::of_send(send);
        let again = send.start;
        if text.trim().is_empty() && offered.is_empty() && !again {
            return (Err(Refusal::bad_input("There is nothing to send.")), None);
        }
        let now = self.0.now;
        if text.trim() == "/exit" && offered.is_empty() && !again {
            let stopped = self.0.change_typed({
                let chat = chat.clone();
                move |conn| ChatSession::stop(conn, &chat, now)
            });
            return (self.sent_after_typed(chat, stopped), None);
        }
        if text.trim().is_empty() && offered.is_empty() {
            let ensured = self.0.session(&chat).ensure(&self.0.lane, now).map(|_| ());
            return (self.sent_after_typed(chat, Ok(ensured)), None);
        }
        let (state_dir, chat_id, send_owned) =
            (self.0.state_dir.clone(), chat.id.clone(), send.clone());
        let stored = self.0.change_typed(move |conn| {
            ChatSession::store(
                conn,
                &state_dir,
                &chat_id,
                &send_owned.text,
                &Offered::of_send(&send_owned),
                now,
            )
        });
        match stored {
            Ok(Ok((stored, typing))) => (Ok(self.messages_outcome(chat, &stored)), Some(typing)),
            Ok(Err(why)) => (Err(Refusal::conflict(why.to_string())), None),
            Err(refused) => (Err(refused), None),
        }
    }

    fn sent_after_typed(
        &self,
        chat: Chat,
        done: Result<Result<(), Error>, Refusal>,
    ) -> Result<ChatPressOutcome, Refusal> {
        match done {
            Ok(Ok(())) => Ok(self.messages_outcome(chat, &[])),
            Ok(Err(why)) => Err(Refusal::conflict(why.to_string())),
            Err(refused) => Err(refused),
        }
    }

    pub fn send_and_type_typed(
        &mut self,
        id: &str,
        send: &ChatSend,
    ) -> Result<ChatPressOutcome, Refusal> {
        let (outcome, typing) = self.send_typed(id, send);
        let Some(typing) = typing else {
            return outcome;
        };
        let chat = self.chat_by_id(id)?;
        match self
            .0
            .session(&chat)
            .type_after(&self.0.lane, &typing, self.0.now)
        {
            Ok(()) => {
                let added = self
                    .0
                    .look_typed(|conn| Chat::messages(conn, &chat.id, typing.n - 1))
                    .unwrap_or_default();
                Ok(self.messages_outcome(chat, &added))
            }
            Err(why) => Err(Refusal::conflict(why.to_string())),
        }
    }

    pub fn seen_typed(&mut self, id: &str, n: i64) -> Result<ChatPressOutcome, Refusal> {
        let id = id.to_string();
        match self
            .0
            .change_typed(move |conn| PlainApi::seen_typed(conn, &id, n))
        {
            Ok(outcome) => outcome,
            Err(refused) => Err(refused),
        }
    }

    pub fn widget_close_typed(&mut self, id: &str, n: i64) -> Result<ChatPressOutcome, Refusal> {
        let (id, now) = (id.to_string(), self.0.now);
        match self
            .0
            .change_typed(move |conn| PlainApi::widget_close_typed(conn, &id, n, now))
        {
            Ok(outcome) => outcome,
            Err(refused) => Err(refused),
        }
    }

    pub fn widget_action_typed(
        &mut self,
        id: &str,
        action: &WidgetAction,
    ) -> Result<ChatPressOutcome, Refusal> {
        let chat = self.chat_by_id(id)?;
        let key = if action.key.is_empty() {
            action.source_component_id.as_str()
        } else {
            action.key.as_str()
        };
        let press = Press {
            n: action.n,
            label: &action.label,
            name: &action.name,
            source: &action.source_component_id,
            key,
            context: action.context.clone(),
        };
        match Widget::act(
            &self.0.lane,
            &self.0.session(&chat),
            &chat,
            self.0.now,
            press,
        ) {
            Ok(added) => Ok(PlainApi::widget_outcome(&added)),
            Err(why) => Err(Refusal::conflict(why.line.trim_end())),
        }
    }

    fn end_typed(&mut self, id: &str, closes: bool) -> ClosedTyped {
        let chat = match self.chat_by_id(id) {
            Ok(chat) => chat,
            Err(missing) => return ClosedTyped::err(missing),
        };
        let (now, kept) = (self.0.now, chat.clone());
        let done = self.0.change_typed(move |conn| {
            if closes {
                ChatSession::close(conn, &kept, now)
            } else {
                ChatSession::stop(conn, &kept, now)
            }
        });
        let outcome = match done {
            Ok(Ok(())) => Ok(self.reloaded_chat_outcome(chat.clone())),
            Ok(Err(why)) => Err(Refusal::conflict(why.to_string())),
            Err(refused) => Err(refused),
        };
        let ended = self.0.ended_of(&chat.id);
        ClosedTyped { outcome, ended }
    }

    pub fn stop_typed(&mut self, id: &str) -> ClosedTyped {
        self.end_typed(id, false)
    }

    pub fn close_typed(&mut self, id: &str) -> ClosedTyped {
        self.end_typed(id, true)
    }

    pub fn model_typed(
        &mut self,
        id: &str,
        model: &str,
        effort: &str,
    ) -> Result<ChatPressOutcome, Refusal> {
        let chat = self.chat_by_id(id)?;
        let state_dir = self.0.state_dir;
        let chosen = self.0.look_typed(|conn| {
            let (cli, _) = ChatSession::model(state_dir, conn, &chat);
            let (kept_model, kept_effort) = Models::of(cli, state_dir).kept(model, effort);
            let refused = [(model, kept_model), (effort, kept_effort)]
                .into_iter()
                .find(|(asked, kept)| !asked.is_empty() && kept.is_empty());
            refused.map(|(asked, _)| format!("{asked} does not run on {}", cli.name()))
        })?;
        if let Some(refused) = chosen {
            return Err(Refusal::conflict(refused));
        }
        match self
            .0
            .session(&chat)
            .choose(&self.0.lane, model, effort, self.0.now)
        {
            Ok(()) => Ok(self.reloaded_chat_outcome(chat)),
            Err(why) => Err(Refusal::conflict(why.to_string())),
        }
    }

    pub fn clear_typed(&mut self, id: &str) -> ClosedTyped {
        let chat = match self.chat_by_id(id) {
            Ok(chat) => chat,
            Err(missing) => return ClosedTyped::err(missing),
        };
        let (now, kept) = (self.0.now, chat.clone());
        let closed = self
            .0
            .change_typed(move |conn| ChatSession::close(conn, &kept, now));
        let outcome = match closed {
            Ok(Err(why)) => Err(Refusal::conflict(why.to_string())),
            Err(refused) => Err(refused),
            Ok(Ok(())) => match self
                .0
                .change_typed(move |conn| Chat::open_record(conn, &json!({}), now))
            {
                Ok(Ok(clean)) => {
                    self.0.ask_chips(&clean, "");
                    Ok(PlainApi::chat_outcome(&clean))
                }
                Ok(Err(why)) => Err(Refusal::failed(why.to_string())),
                Err(refused) => Err(refused),
            },
        };
        let ended = self.0.ended_of(&chat.id);
        ClosedTyped { outcome, ended }
    }

    pub fn undo_typed(
        &mut self,
        id: &str,
        n: i64,
        undoer: impl FnOnce(&L, &Chat, &str) -> Result<String, Undo>,
    ) -> Result<ChatPressOutcome, Refusal> {
        let chat = self.chat_by_id(id)?;
        let chat_id = chat.id.clone();
        let claimed = match self
            .0
            .change_typed(move |conn| Chat::claim_undo(conn, &chat_id, n))
        {
            Ok(Some(token)) => token,
            Ok(None) => {
                return Err(Refusal::conflict(
                    "That change cannot be undone, or was undone already.",
                ));
            }
            Err(refused) => return Err(refused),
        };
        let (chat_id, now) = (chat.id.clone(), self.0.now);
        match undoer(&self.0.lane, &chat, &claimed) {
            Ok(said) => {
                let line = format!("Undone: {said}");
                self.0
                    .lane
                    .write(move |conn| Chat::status(conn, &chat_id, &line, now))
                    .or_log("chat undone line");
                Ok(PlainApi::undo_outcome(said))
            }
            Err(why) => {
                if matches!(why, Undo::Refused(_)) {
                    self.0
                        .lane
                        .write(move |conn| Chat::mark(conn, &chat_id, n, "undone", json!(false)))
                        .or_log("chat undone mark");
                }
                Err(Refusal::conflict(why.to_string()))
            }
        }
    }
}
