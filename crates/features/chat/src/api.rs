use std::sync::Arc;

use prw_answers::chat::{ChatFileAttach, ChatPressOutcome, ChatSend, ChatTextAttach, WidgetAction};
use prw_answers::refusal::Refusal;
use prw_core::cli::provider::Provider;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::record::Record;
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::apityped::{PlainApi, TypedApi};
use crate::origin::Origin;
use crate::session::{ChatSession, Typing};
use crate::undo::Undo;
use crate::Error;

type Answer = (u16, Value);

#[must_use = "a closed chat's program ends only when the caller finishes this"]
pub struct Closed {
    answer: Answer,
    ended: Option<Record>,
}

impl Closed {
    pub(crate) fn from_typed(answer: Answer, ended: Option<Record>) -> Self {
        Self { answer, ended }
    }

    pub fn answered(self, finish: impl FnOnce(Record)) -> Answer {
        if let Some(record) = self.ended {
            finish(record);
        }
        self.answer
    }
}

pub struct Api<'a, L: Lane = Direct<'a>> {
    pub(crate) state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    pub(crate) lane: L,
    pub(crate) now: i64,
    pub(crate) card: &'a str,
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

    pub(crate) fn session<'s>(&'s self, chat: &'s Chat) -> ChatSession<'s> {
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

    pub(crate) fn ask_chips(&self, chat: &Chat, card: &str) {
        let Some((provider, notifier)) = &self.chips else {
            return;
        };
        let claimed = chat.clone();
        if self
            .lane
            .write(move |conn| crate::chips::Chips::claim(conn, &claimed))
            .unwrap_or(false)
        {
            crate::chips::Chips::spawn(
                self.state_dir.clone(),
                chat.id.clone(),
                card.to_string(),
                self.now,
                Arc::clone(provider),
                Arc::clone(notifier),
            );
        }
    }

    pub(crate) fn look_typed<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Refusal> {
        self.lane
            .read(job)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    pub(crate) fn change_typed<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        self.lane
            .write(job)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    fn answer(status: u16, message: &str) -> Answer {
        (status, json!({"ok": false, "message": message}))
    }

    fn not_there() -> Answer {
        Self::answer(404, "That chat is not there.")
    }

    fn chat_of(&self, request: &Value) -> Result<Chat, Answer> {
        self.look_typed(|conn| Chat::get(conn, request["id"].as_str().unwrap_or("")))
            .map_err(|refused| PlainApi::outcome_answer(Err::<ChatPressOutcome, Refusal>(refused)))?
            .ok_or_else(Self::not_there)
    }

    pub(crate) fn opened(
        conn: &mut Db,
        args: &Value,
        extra: &str,
        now: i64,
    ) -> Result<(bool, Chat), Error> {
        let known = Chat::find_open(conn, args).is_some();
        let chat = Chat::open_record(conn, args, now)?;
        if !extra.is_empty() {
            Origin::keep_first(conn, &chat.id, extra);
        }
        Ok((known, chat))
    }

    pub fn open(&mut self, request: &Value, extra: &str) -> Answer {
        PlainApi::outcome_answer(TypedApi(self).open_typed(&request["args"], extra))
    }

    pub(crate) fn stopped_and_down(&self, chat: &Chat) -> bool {
        chat.state == "stopped"
            && self
                .look_typed(|conn| ChatSession::live(conn, chat).is_none())
                .unwrap_or(false)
    }

    fn send_of(request: &Value) -> ChatSend {
        let map_attach = |field: &str, text_key: &str| -> Vec<(String, String)> {
            request[field]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .map(|one| {
                            (
                                one["name"].as_str().unwrap_or("").to_string(),
                                one[text_key].as_str().unwrap_or("").to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        ChatSend {
            text: request["text"].as_str().unwrap_or("").to_string(),
            texts: map_attach("texts", "text")
                .into_iter()
                .map(|(name, text)| ChatTextAttach { name, text })
                .collect(),
            files: map_attach("files", "b64")
                .into_iter()
                .map(|(name, b64)| ChatFileAttach { name, b64 })
                .collect(),
            start: request["start"] == true,
        }
    }

    pub fn send(&mut self, request: &Value) -> (Answer, Option<Typing>) {
        let id = request["id"].as_str().unwrap_or("");
        let (outcome, typing) = TypedApi(self).send_typed(id, &Self::send_of(request));
        (PlainApi::outcome_answer(outcome), typing)
    }

    pub fn send_and_type(&mut self, request: &Value) -> Answer {
        let id = request["id"].as_str().unwrap_or("");
        PlainApi::outcome_answer(TypedApi(self).send_and_type_typed(id, &Self::send_of(request)))
    }

    fn typed_on(
        &mut self,
        request: &Value,
        usage: &'static str,
        run: impl FnOnce(&mut TypedApi<'a, '_, L>, &str) -> Option<Result<ChatPressOutcome, Refusal>>,
    ) -> Answer {
        let chat = match self.chat_of(request) {
            Ok(chat) => chat,
            Err(missing) => return missing,
        };
        let mut typed = TypedApi(self);
        match run(&mut typed, &chat.id) {
            Some(outcome) => PlainApi::outcome_answer(outcome),
            None => Self::answer(400, usage),
        }
    }

    pub fn seen(&mut self, request: &Value) -> Answer {
        self.typed_on(request, "send {\"id\", \"n\"}", |api, id| {
            request["n"]
                .as_i64()
                .filter(|n| *n >= 0)
                .map(|n| api.seen_typed(id, n))
        })
    }

    pub fn widget_close(&mut self, request: &Value) -> Answer {
        self.typed_on(request, "send {\"id\", \"n\"}", |api, id| {
            request["n"].as_i64().map(|n| api.widget_close_typed(id, n))
        })
    }

    pub fn widget_action(&mut self, request: &Value) -> Answer {
        let action = &request["action"];
        self.typed_on(
            request,
            "send {\"id\", \"n\", \"label\", \"key\", \"action\": {\"name\", \"sourceComponentId\", \"context\"}}",
            |api, id| {
                let (n, name, source) = (
                    request["n"].as_i64()?,
                    action["name"].as_str()?,
                    action["sourceComponentId"].as_str()?,
                );
                let press = WidgetAction {
                    n,
                    label: request["label"].as_str().unwrap_or(name).to_string(),
                    key: request["key"].as_str().unwrap_or(source).to_string(),
                    name: name.to_string(),
                    source_component_id: source.to_string(),
                    context: action["context"].clone(),
                };
                Some(api.widget_action_typed(id, &press))
            },
        )
    }

    pub(crate) fn ended_of(&self, id: &str) -> Option<Record> {
        self.look_typed(|conn| {
            let chat = Chat::get(conn, id)?;
            self.session(&chat).unfinished(conn)
        })
        .ok()
        .flatten()
    }

    pub fn stop(&mut self, request: &Value) -> Closed {
        TypedApi(self)
            .stop_typed(request["id"].as_str().unwrap_or(""))
            .into_closed()
    }

    pub fn model(&mut self, request: &Value) -> Answer {
        self.typed_on(
            request,
            "send {\"id\", \"model\", \"effort\"}",
            |api, id| {
                let model = request["model"].as_str()?;
                let effort = request["effort"].as_str()?;
                Some(api.model_typed(id, model, effort))
            },
        )
    }

    pub fn close(&mut self, request: &Value) -> Closed {
        TypedApi(self)
            .close_typed(request["id"].as_str().unwrap_or(""))
            .into_closed()
    }

    pub fn clear(&mut self, request: &Value) -> Closed {
        TypedApi(self)
            .clear_typed(request["id"].as_str().unwrap_or(""))
            .into_closed()
    }

    pub fn undo(
        &mut self,
        request: &Value,
        undoer: impl FnOnce(&L, &Chat, &str) -> Result<String, Undo>,
    ) -> Answer {
        self.typed_on(request, "send {\"id\", \"n\"}", |api, id| {
            request["n"].as_i64().map(|n| api.undo_typed(id, n, undoer))
        })
    }
}

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
