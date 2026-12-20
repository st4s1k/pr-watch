use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use prw_answers::newticket::{
    Draft, DraftPress, DraftRead, DraftReply, DraftSaid, DraftWritten, NeededAnswer, NeededHow,
    NeededOpened,
};
use prw_answers::refusal::Refusal;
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
use prw_tickets::Others;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cardsources::CardSources;
use crate::chatundo::ChatUndo;
use crate::chatwrites::{ChatOpened, ChatWrite, ChipsClaimed, ChipsKept, Plain};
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
        let opened = runtime.write_blocking(ChatOpened {
            body: request.clone(),
            registry: Arc::clone(&runtime.registry),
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
            rt.write_blocking(ChipsKept { id, lines })
                .or_log("chat chips");
        });
    }

    fn prepare_chips(rt: &AppRuntime, id: &str, card: &str) -> Option<PreparedChips> {
        Chips::prepare_claimed_at(
            &rt.state_dir,
            id,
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

    fn plain(runtime: &AppRuntime, plain: Plain, request: &Value) -> (u16, Value) {
        let write = ChatWrite {
            plain,
            body: request.clone(),
        };
        runtime
            .write_blocking(write)
            .unwrap_or_else(|why| Self::failed(&why))
    }

    pub fn widget_close(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        Self::plain(runtime, Plain::WidgetClose, request)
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
        let need_chips =
            clean.and_then(|id| runtime.write_blocking(ChipsClaimed { id }).ok().flatten());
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
        Self::plain(runtime, Plain::Seen, request)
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

    pub fn draft_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        chat: &str,
    ) -> Result<DraftRead, Refusal> {
        let Ok(mut conn) = Store::open_read(&state_dir.db()) else {
            return Err(Refusal::failed("the read broke"));
        };
        let (code, value) =
            Self::new_ticket(state_dir, parts, &mut conn).read(&json!({"chat": chat}));
        if code == 200 {
            let draft: Draft =
                serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))?;
            return Ok(DraftRead::Draft(Box::new(draft)));
        }
        if code == 404 {
            if value["written"].is_object() {
                let written: DraftWritten = serde_json::from_value(value["written"].clone())
                    .map_err(|why| Refusal::failed(why.to_string()))?;
                return Ok(DraftRead::Written(written));
            }
            return Ok(DraftRead::Missing);
        }
        Err(Refusal::from_reply(code, &value))
    }

    fn draft_reply(code: u16, value: &Value) -> DraftReply {
        let text = |field: &str| value[field].as_str().unwrap_or_default().to_string();
        DraftReply {
            code,
            said: DraftSaid {
                ok: code < 400 && value["ok"] == true,
                message: text("message"),
                link: text("link"),
                duplicate: text("duplicate"),
                changed: value["changed"] == true,
                version: value["version"].as_i64(),
            },
            key: text("key"),
            not_linked: value["notLinked"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|one| one.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            changed_in_jira: value["changedInJira"] == true,
        }
    }

    pub fn press_draft_typed(
        runtime: &AppRuntime,
        chat: &str,
        version: Option<i64>,
        press: &DraftPress,
    ) -> Result<DraftReply, Refusal> {
        let (code, value) = match press {
            DraftPress::Create { anyway } => {
                let _flight = match Self::flight(runtime, "draft", chat) {
                    Ok(flight) => flight,
                    Err((code, body)) => return Ok(Self::draft_reply(code, &body)),
                };
                let req = json!({"chat": chat, "version": version, "anyway": anyway});
                Self::ticket_api(runtime).make(&req, runtime.parts.board())
            }
            DraftPress::Update => {
                let _flight = match Self::flight(runtime, "draft", chat) {
                    Ok(flight) => flight,
                    Err((code, body)) => return Ok(Self::draft_reply(code, &body)),
                };
                let req = json!({"chat": chat, "version": version});
                Self::ticket_api(runtime).change(&req, runtime.parts.board())
            }
            DraftPress::Unlink { key } => {
                let req = json!({"chat": chat, "version": version, "key": key});
                Self::plain(runtime, Plain::Unlink, &req)
            }
            DraftPress::Title { summary } => {
                let req = json!({"chat": chat, "version": version, "summary": summary});
                Self::plain(runtime, Plain::Title, &req)
            }
            DraftPress::Discard => {
                let req = json!({"chat": chat, "version": version});
                Self::plain(runtime, Plain::Discard, &req)
            }
        };
        if code < 400 {
            runtime.nudge();
        }
        Ok(Self::draft_reply(code, &value))
    }

    pub fn needed_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
    ) -> Result<NeededAnswer, Refusal> {
        let Ok(mut conn) = Store::open_read(&state_dir.db()) else {
            return Err(Refusal::failed("the read broke"));
        };
        let (code, value) = Self::new_ticket(state_dir, parts, &mut conn).needed();
        if code >= 400 {
            return Err(Refusal::from_reply(code, &value));
        }
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn needed_open_typed(
        runtime: &AppRuntime,
        id: &str,
        how: NeededHow,
    ) -> Result<NeededOpened, Refusal> {
        let _flight = match Self::flight(runtime, "needed", id) {
            Ok(flight) => flight,
            Err((code, body)) => return Err(Refusal::from_reply(code, &body)),
        };
        let (code, value) =
            Self::ticket_api(runtime).needed_open(&json!({"id": id, "how": how.as_str()}));
        if code >= 400 {
            return Err(Refusal::from_reply(code, &value));
        }
        runtime.nudge();
        Ok(NeededOpened {
            chat_id: value["chat"]["id"].as_str().unwrap_or_default().to_string(),
        })
    }

    pub fn needed_dismiss_typed(runtime: &AppRuntime, id: &str) -> Result<(), Refusal> {
        let (code, value) = Self::plain(runtime, Plain::Dismiss, &json!({"id": id}));
        if code >= 400 {
            return Err(Refusal::from_reply(code, &value));
        }
        runtime.nudge();
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/chatroutes.rs"]
pub(crate) mod tests;
