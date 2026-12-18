use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use prw_chat::api::Api;
use prw_chat::chips::{Chips, PreparedChips};
use prw_chat::session::{ChatSession, PreparedTyping, Typing};
use prw_chat::view::View;
use prw_core::log::{self, OrLog};
use prw_newticket::api::NewTicketApi;
use prw_reads::cardtext::CardText;
use prw_sessions::lane::Lane;
use prw_sessions::record::Record;
use prw_sessions::sender::Sender;
use prw_store::chat::Chat;
use prw_store::store::{self, Store};
use prw_tickets::question::Question;
use prw_tickets::{CommentSeen, Others};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cardsources::CardSources;
use crate::chatundo::ChatUndo;
use crate::inflight::FlightGuard;
use crate::lane::RuntimeLane;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const TYPING_WAIT: Duration = Duration::from_secs(60);
const PRESS_WAIT: Duration = Duration::from_secs(30);

pub struct ChatRoutes;

impl ChatRoutes {
    pub fn read(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let since = ask
            .get("since")
            .and_then(|since| since.parse().ok())
            .unwrap_or(0);
        let id = ask.get("id").map_or("", String::as_str);
        let Ok(conn) = Store::open_read(&state_dir.db()) else {
            return (500, json!({"ok": false, "message": "the read broke"}));
        };
        let view = View::of(state_dir, &conn, parts.board());
        let (code, mut body) = view.read(id, since, clock::now());
        let carded = Chat::get(&conn, id)
            .filter(|chat| chat.args["key"].is_string() || chat.args["pr"].is_string());
        if let Some(chat) = carded {
            if let Some(key) = chat.args["key"].as_str() {
                let asked = chat.args["question"].as_str();
                if Others::waits(&conn, key, asked) {
                    body["waits"] = json!(true);
                }
            }
        }
        (code, body)
    }

    fn failed(why: &dyn std::fmt::Display) -> (u16, Value) {
        (500, json!({"ok": false, "message": why.to_string()}))
    }

    fn flight(runtime: &AppRuntime, what: &str, id: &str) -> Result<FlightGuard, (u16, Value)> {
        let key = format!("{what}:{id}");
        let held = if what == "chat" {
            runtime.inflight.wait_enter(&key, PRESS_WAIT)
        } else {
            runtime.inflight.try_enter(&key)
        };
        held.ok_or_else(|| {
            (
                409,
                json!({"ok": false, "message": "That is being worked on. Try again in a moment."}),
            )
        })
    }

    fn text<'a>(request: &'a Value, field: &str) -> &'a str {
        request[field].as_str().unwrap_or("")
    }

    pub fn open(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let registry = Arc::clone(&runtime.registry);
        let body = request.clone();
        let opened = runtime.write_blocking(move |conn| {
            let now = clock::now();
            let opened = Api::open_plain(conn, &body, now);
            let chat = opened.1["chat"]["id"]
                .as_str()
                .and_then(|id| Chat::get(conn, id));
            if let Some((id, key)) = chat
                .as_ref()
                .and_then(|chat| Some((&chat.id, chat.ticket()?)))
            {
                CommentSeen {
                    reg: &registry,
                    key,
                    now,
                }
                .into_chat(conn, id);
            }
            let need_chips = chat
                .as_ref()
                .filter(|chat| Chips::claim(conn, chat))
                .map(|chat| chat.id.clone());
            (opened, need_chips)
        });
        match opened {
            Ok((answer, need_chips)) => {
                if let Some(id) = need_chips {
                    Self::ask_chips(runtime, id, true);
                }
                answer
            }
            Err(why) => Self::failed(&why),
        }
    }

    fn ask_chips(runtime: &Arc<AppRuntime>, id: String, with_card: bool) {
        let rt = Arc::clone(runtime);
        runtime.tokio.spawn_blocking(move || {
            if rt.cancel.is_cancelled() {
                return;
            }
            let card = if with_card {
                Self::card_text(&rt, &id)
            } else {
                String::new()
            };
            if rt.cancel.is_cancelled() {
                return;
            }
            let Some(prepared) = Self::prepare_chips(&rt, &id, &card) else {
                return;
            };
            if rt.cancel.is_cancelled() {
                return;
            }
            let Some(lines) = prepared.ask(rt.parts.claude()) else {
                return;
            };
            if rt.cancel.is_cancelled() {
                return;
            }
            rt.write_blocking(move |conn| Chips::keep(conn, &id, &lines, clock::now()))
                .or_log("chat chips");
        });
    }

    fn prepare_chips(rt: &AppRuntime, id: &str, card: &str) -> Option<PreparedChips> {
        let mut conn = store::open(&rt.state_dir.db()).ok()?;
        let chat = Chat::get(&conn, id)?;
        Chips::prepare_claimed(
            &rt.state_dir,
            &mut conn,
            &chat,
            card,
            clock::now(),
            rt.parts.claude(),
            rt.parts.notifier(),
        )
    }

    fn card_text(runtime: &AppRuntime, id: &str) -> String {
        Self::card_text_when(runtime, id, false)
    }

    fn card_text_when(runtime: &AppRuntime, id: &str, when_live: bool) -> String {
        let Ok(conn) = runtime.reader() else {
            return String::new();
        };
        let Some(chat) = Chat::get(&conn, id) else {
            return String::new();
        };
        if !when_live && ChatSession::live(&conn, &chat).is_some() {
            return String::new();
        }
        let asked = chat.args["key"]
            .as_str()
            .zip(chat.args["question"].as_str())
            .and_then(|(key, id)| Others::question_text(&conn, key, id));
        let card = chat.card().and_then(|target| {
            CardText::of(
                &CardSources::of(&runtime.state_dir, &*runtime.parts)
                    .with_registry(&runtime.registry),
            )
            .text(target, clock::now())
            .ok()
        });
        [asked, card]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn api<'a>(runtime: &'a AppRuntime, card: &'a str) -> Api<'a, RuntimeLane<'a>> {
        let parts = &*runtime.parts;
        Api::over(
            RuntimeLane(runtime),
            &runtime.state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
            clock::now(),
        )
        .with_card(card)
    }

    fn new_ticket<'a>(
        state_dir: &'a StateDir,
        parts: &'a dyn BackendParts,
        conn: &'a mut store::Db,
    ) -> NewTicketApi<'a> {
        NewTicketApi::new(
            state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
            conn,
            clock::now(),
        )
    }

    fn ticket_api(runtime: &AppRuntime) -> NewTicketApi<'_, RuntimeLane<'_>> {
        let parts = &*runtime.parts;
        NewTicketApi::over(
            RuntimeLane(runtime),
            &runtime.state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
            clock::now(),
        )
    }

    pub fn send(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let id = Self::text(request, "id").to_string();
        let flight = match Self::flight(runtime, "chat", &id) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let card = Self::card_text(runtime, &id);
        let (answer, typing) = Self::api(runtime, &card).send(request);
        if answer.0 == 200 {
            Self::reply_answers(runtime, &id, request);
        }
        drop(flight);
        if let Some(typing) = typing {
            Self::type_after(runtime, id, card, typing);
        }
        runtime.nudge();
        answer
    }

    fn reply_answers(runtime: &AppRuntime, id: &str, body: &Value) {
        let text = Self::text(body, "text").trim();
        let lane = RuntimeLane(runtime);
        let replies = !text.is_empty() && !text.starts_with('/');
        let ticketed = lane
            .read(|conn| Chat::get(conn, id).is_some_and(|chat| chat.ticket().is_some()))
            .unwrap_or(false);
        if !replies || !ticketed {
            return;
        }
        let run = runtime.parts.ticket_run(&runtime.state_dir, None);
        if let Err(why) = Question::replied_in(&runtime.registry, &lane, &run, id, clock::now()) {
            log::action(&format!("chat {id}: {why}"));
        }
    }

    fn type_after(runtime: &Arc<AppRuntime>, id: String, card: String, typing: Typing) {
        let rt = Arc::clone(runtime);
        runtime
            .typer
            .push(move || Self::typed(&rt, &id, &card, &typing));
    }

    fn typed(rt: &AppRuntime, id: &str, card: &str, typing: &Typing) {
        let _flight = rt.inflight.wait_enter(&format!("chat:{id}"), TYPING_WAIT);
        let lane = RuntimeLane(rt);
        let now = clock::now();
        let Some(chat) = lane.read(|conn| Chat::get(conn, id)).ok().flatten() else {
            let why = "the chat could not be read";
            log::action(&format!("chat {id}: {why}"));
            ChatSession::not_taken(&lane, id, &why, now);
            return;
        };
        let parts = &*rt.parts;
        let session = ChatSession::of(
            &rt.state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
            &chat,
        )
        .with_card(card);
        let prepared = match session.prepare_type_after(&lane, typing, now) {
            Ok(PreparedTyping::Done) => return,
            Ok(prepared) => prepared,
            Err(why) => {
                log::action(&format!("chat {id}: {why}"));
                return;
            }
        };
        let outcome =
            ChatSession::send_prepared(&Sender::new(&rt.state_dir, parts.sessions()), &prepared);
        if let Err(why) = session.finish_type_after(&lane, prepared, outcome, clock::now()) {
            log::action(&format!("chat {id}: {why}"));
        }
        rt.nudge();
    }

    pub fn widget(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let id = Self::text(request, "id");
        let _flight = match Self::flight(runtime, "chat", id) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let card = Self::card_text(runtime, id);
        let answer = Self::api(runtime, &card).widget_action(request);
        runtime.nudge();
        answer
    }

    pub fn widget_close(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let body = request.clone();
        runtime
            .write_blocking(move |conn| Api::widget_close_plain(conn, &body, clock::now()))
            .unwrap_or_else(|why| Self::failed(&why))
    }

    fn finish(runtime: &AppRuntime, record: Record) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        runtime.tokio.spawn_blocking(move || {
            ChatSession::finish(&state_dir, parts.sessions(), parts.programs(), &record);
        });
    }

    pub fn stop(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let _flight = match Self::flight(runtime, "chat", Self::text(request, "id")) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let answer = Self::api(runtime, "")
            .stop(request)
            .answered(|record| Self::finish(runtime, record));
        runtime.nudge();
        answer
    }

    pub fn model(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let id = Self::text(request, "id");
        let _flight = match Self::flight(runtime, "chat", id) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let card = Self::card_text_when(runtime, id, true);
        let answer = Self::api(runtime, &card).model(request);
        runtime.nudge();
        answer
    }

    pub fn close(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let _flight = match Self::flight(runtime, "chat", Self::text(request, "id")) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let answer = Self::api(runtime, "")
            .close(request)
            .answered(|record| Self::finish(runtime, record));
        runtime.nudge();
        answer
    }

    pub fn clear(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let flight = match Self::flight(runtime, "chat", Self::text(request, "id")) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let answer = Self::api(runtime, "")
            .clear(request)
            .answered(|record| Self::finish(runtime, record));
        drop(flight);
        let clean = answer.1["chat"]["id"].as_str().map(str::to_string);
        let need_chips = clean.and_then(|id| {
            runtime
                .write_blocking(move |conn| {
                    Chat::get(conn, &id)
                        .filter(|chat| Chips::claim(conn, chat))
                        .map(|chat| chat.id)
                })
                .ok()
                .flatten()
        });
        if let Some(id) = need_chips {
            Self::ask_chips(runtime, id, false);
        }
        runtime.nudge();
        answer
    }

    pub fn undo(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let _flight = match Self::flight(runtime, "chat", Self::text(request, "id")) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let answer = Self::api(runtime, "").undo(request, |_, chat, token| {
            ChatUndo::run(runtime, chat, token)
        });
        runtime.nudge();
        answer
    }

    pub fn seen(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let body = request.clone();
        runtime
            .write_blocking(move |conn| Api::seen_plain(conn, &body))
            .unwrap_or_else(|why| Self::failed(&why))
    }

    pub fn ticket_chats(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let Ok(conn) = Store::open_read(&state_dir.db()) else {
            return (500, json!({"ok": false, "message": "the read broke"}));
        };
        let keys = ask.get("keys").cloned().unwrap_or_default();
        let wanted: Vec<&str> = keys
            .split(',')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .collect();
        (
            200,
            View::of(state_dir, &conn, parts.board()).ticket_chats(&wanted),
        )
    }

    pub fn draft(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let Ok(mut conn) = Store::open_read(&state_dir.db()) else {
            return (500, json!({"ok": false, "message": "the read broke"}));
        };
        Self::new_ticket(state_dir, parts, &mut conn).read(&json!({"chat": ask.get("chat")}))
    }

    pub fn create(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let _flight = match Self::flight(runtime, "draft", Self::text(request, "chat")) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let answer = Self::ticket_api(runtime).make(request, runtime.parts.board());
        runtime.nudge();
        answer
    }

    pub fn update(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let _flight = match Self::flight(runtime, "draft", Self::text(request, "chat")) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let answer = Self::ticket_api(runtime).change(request, runtime.parts.board());
        runtime.nudge();
        answer
    }

    pub fn unlink(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let body = request.clone();
        runtime
            .write_blocking(move |conn| NewTicketApi::unlink(conn, &body))
            .unwrap_or_else(|why| Self::failed(&why))
    }

    pub fn title(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let body = request.clone();
        runtime
            .write_blocking(move |conn| NewTicketApi::title(conn, &body, clock::now()))
            .unwrap_or_else(|why| Self::failed(&why))
    }

    pub fn discard(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let body = request.clone();
        runtime
            .write_blocking(move |conn| NewTicketApi::discard(conn, &body, clock::now()))
            .unwrap_or_else(|why| Self::failed(&why))
    }

    pub fn needed(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        let Ok(mut conn) = Store::open_read(&state_dir.db()) else {
            return (500, json!({"ok": false, "message": "the read broke"}));
        };
        Self::new_ticket(state_dir, parts, &mut conn).needed()
    }

    pub fn needed_open(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let _flight = match Self::flight(runtime, "needed", Self::text(request, "id")) {
            Ok(flight) => flight,
            Err(busy) => return busy,
        };
        let answer = Self::ticket_api(runtime).needed_open(request);
        runtime.nudge();
        answer
    }

    pub fn needed_dismiss(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let body = request.clone();
        runtime
            .write_blocking(move |conn| NewTicketApi::dismiss(conn, &body))
            .unwrap_or_else(|why| Self::failed(&why))
    }
}

#[cfg(test)]
#[path = "tests/chatroutes.rs"]
pub(crate) mod tests;
