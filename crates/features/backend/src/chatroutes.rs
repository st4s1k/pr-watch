use std::sync::Arc;
use std::time::Duration;

use prw_answers::chat::{
    ChatPress, ChatPressOutcome, ChatSend, ThreadAnswer, TicketChatsAnswer, WidgetAction,
};
use prw_answers::newticket::{
    Draft, DraftPress, DraftRead, DraftReply, DraftSaid, DraftWritten, NeededAnswer, NeededHow,
    NeededOpened,
};
use prw_answers::refusal::Refusal;
use prw_chat::api::Api;
use prw_chat::apityped::TypedApi;
use prw_chat::chips::{Chips, PreparedChips};
use prw_chat::session::{ChatSession, PreparedTyping, Typing};
use prw_chat::view::View;
use prw_core::log::{self, OrLog};
use prw_newticket::api::NewTicketApi;
use prw_reads::cardtext::CardText;
use prw_sessions::hosted::Hosted;
use prw_sessions::lane::Lane;
use prw_sessions::sender::Sender;
use prw_store::chat::Chat;
use prw_store::store::{self, Store};
use prw_tickets::question::Question;
use prw_tickets::{CommentSeen, NewComment, Others};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cardsources::CardSources;
use crate::chatundo::ChatUndo;
use crate::chatwrites::{
    ChatOpened, ChatPlain, ChatTypedWrite, ChatWrite, ChipsClaimed, ChipsKept, OpenedTriage, Plain,
};
use crate::inflight::FlightGuard;
use crate::lane::RuntimeLane;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const TYPING_WAIT: Duration = Duration::from_secs(60);
const PRESS_WAIT: Duration = Duration::from_secs(30);

pub struct ChatRoutes;

impl ChatRoutes {
    pub fn read_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        id: &str,
        since: i64,
    ) -> Result<ThreadAnswer, Refusal> {
        let conn =
            Store::open_read(&state_dir.db()).map_err(|_| Refusal::failed("the read broke"))?;
        let view = View::of(state_dir, &conn, parts.board());
        let (code, mut body) = view.read(id, since, clock::now());
        if code >= 400 {
            return Err(Refusal::from_reply(code, &body));
        }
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
        serde_json::from_value(body).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn ticket_chats_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        keys: &[&str],
    ) -> Result<TicketChatsAnswer, Refusal> {
        let conn =
            Store::open_read(&state_dir.db()).map_err(|_| Refusal::failed("the read broke"))?;
        let value = View::of(state_dir, &conn, parts.board()).ticket_chats(keys);
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn press_typed(
        runtime: &Arc<AppRuntime>,
        press: &ChatPress,
    ) -> Result<ChatPressOutcome, Refusal> {
        match press {
            ChatPress::Open { args } => Self::open_typed(runtime, args),
            ChatPress::Send { id, send } => Self::send_typed(runtime, id, send),
            ChatPress::Stop { id } => Self::stop_typed(runtime, id),
            ChatPress::Model { id, model, effort } => Self::model_typed(runtime, id, model, effort),
            ChatPress::Close { id } => Self::close_typed(runtime, id),
            ChatPress::Clear { id } => Self::clear_typed(runtime, id),
            ChatPress::Undo { id, n } => Self::undo_typed(runtime, id, *n),
            ChatPress::Seen { id, n } => Self::plain_typed(
                runtime,
                ChatPlain::Seen {
                    id: id.clone(),
                    n: *n,
                },
            ),
            ChatPress::Widget { id, action } => Self::widget_typed(runtime, id, action),
            ChatPress::WidgetClose { id, n } => Self::plain_typed(
                runtime,
                ChatPlain::WidgetClose {
                    id: id.clone(),
                    n: *n,
                },
            ),
        }
    }

    fn failed(why: &dyn std::fmt::Display) -> (u16, Value) {
        (500, json!({"ok": false, "message": why.to_string()}))
    }

    fn flight(runtime: &AppRuntime, what: &str, id: &str) -> Result<FlightGuard, Refusal> {
        let key = format!("{what}:{id}");
        let held = if what == "chat" {
            runtime.inflight.wait_enter(&key, PRESS_WAIT)
        } else {
            runtime.inflight.try_enter(&key)
        };
        held.ok_or_else(|| Refusal::conflict("That is being worked on. Try again in a moment."))
    }

    fn open_typed(runtime: &Arc<AppRuntime>, args: &Value) -> Result<ChatPressOutcome, Refusal> {
        let (outcome, need_chips, triage) = runtime
            .write_blocking(ChatOpened {
                args: args.clone(),
                registry: Arc::clone(&runtime.registry),
            })
            .map_err(|why| Refusal::failed(why.to_string()))?;
        if let Some(triage) = triage {
            let rt = Arc::clone(runtime);
            runtime.typer.push(move || Self::wake_triage(&rt, &triage));
        } else if let Some(id) = need_chips {
            Self::ask_chips(runtime, id, true);
        }
        outcome
    }

    fn wake_triage(rt: &AppRuntime, triage: &OpenedTriage) {
        let id = triage.chat_id.as_str();
        let _flight = rt.inflight.wait_enter(&format!("chat:{id}"), TYPING_WAIT);
        let card = Self::card_text(rt, id);
        let lane = RuntimeLane(rt);
        let now = clock::now();
        let chat = match lane.read(|conn| Chat::get(conn, id)) {
            Ok(Some(chat)) => chat,
            Ok(None) => return,
            Err(why) => {
                Err::<(), _>(why).or_log("chat triage read");
                return;
            }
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
        .with_card(&card);
        match session.wake_with(&lane, triage.n, &triage.prompt, now) {
            Ok(()) => {
                let reg = Arc::clone(&rt.registry);
                let key = triage.key.clone();
                let comment_id = triage.comment_id.clone();
                lane.write(move |conn| {
                    if !comment_id.is_empty() {
                        NewComment::mark_triaged(conn, &key, &comment_id);
                    }
                    CommentSeen {
                        reg: &reg,
                        key: &key,
                        now,
                    }
                    .press(conn)
                    .or_log("comment seen");
                })
                .or_log("chat triage mark");
            }
            Err(why) => log::action(&format!("chat {id}: {why}")),
        }
        rt.nudge();
    }

    fn ask_chips(runtime: &Arc<AppRuntime>, id: String, with_card: bool) {
        let rt = Arc::clone(runtime);
        runtime.spawn_beside(move || {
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
            rt.write_blocking_quiet(ChipsKept { id, lines })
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

    fn send_typed(
        runtime: &Arc<AppRuntime>,
        id: &str,
        send: &ChatSend,
    ) -> Result<ChatPressOutcome, Refusal> {
        let flight = Self::flight(runtime, "chat", id)?;
        let card = Self::card_text(runtime, id);
        let mut api = Self::api(runtime, &card);
        let (outcome, typing) = TypedApi(&mut api).send_typed(id, send);
        if outcome.is_ok() {
            Self::reply_answers(runtime, id, &send.text);
        }
        drop(flight);
        if let Some(typing) = typing {
            Self::type_after(runtime, id.to_string(), card, typing);
        }
        runtime.nudge();
        outcome
    }

    fn reply_answers(runtime: &AppRuntime, id: &str, raw_text: &str) {
        let text = raw_text.trim();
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
    }

    fn widget_typed(
        runtime: &AppRuntime,
        id: &str,
        action: &WidgetAction,
    ) -> Result<ChatPressOutcome, Refusal> {
        let _flight = Self::flight(runtime, "chat", id)?;
        let card = Self::card_text(runtime, id);
        let mut api = Self::api(runtime, &card);
        let outcome = TypedApi(&mut api).widget_action_typed(id, action);
        runtime.nudge();
        outcome
    }

    fn plain_typed(runtime: &AppRuntime, write: ChatPlain) -> Result<ChatPressOutcome, Refusal> {
        runtime
            .write_blocking(ChatTypedWrite(write))
            .map_err(|why| Refusal::failed(why.to_string()))?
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

    fn finish(runtime: &AppRuntime, ended: Hosted) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        runtime.spawn_beside(move || {
            ChatSession::finish(&state_dir, parts.sessions(), parts.programs(), &ended);
        });
    }

    fn stop_typed(runtime: &Arc<AppRuntime>, id: &str) -> Result<ChatPressOutcome, Refusal> {
        let _flight = Self::flight(runtime, "chat", id)?;
        let mut api = Self::api(runtime, "");
        let outcome = TypedApi(&mut api)
            .stop_typed(id)
            .answered(|record| Self::finish(runtime, record));
        runtime.nudge();
        outcome
    }

    fn model_typed(
        runtime: &Arc<AppRuntime>,
        id: &str,
        model: &str,
        effort: &str,
    ) -> Result<ChatPressOutcome, Refusal> {
        let _flight = Self::flight(runtime, "chat", id)?;
        let card = Self::card_text_when(runtime, id, true);
        let mut api = Self::api(runtime, &card);
        let outcome = TypedApi(&mut api).model_typed(id, model, effort);
        runtime.nudge();
        outcome
    }

    fn close_typed(runtime: &Arc<AppRuntime>, id: &str) -> Result<ChatPressOutcome, Refusal> {
        let _flight = Self::flight(runtime, "chat", id)?;
        let mut api = Self::api(runtime, "");
        let outcome = TypedApi(&mut api)
            .close_typed(id)
            .answered(|record| Self::finish(runtime, record));
        runtime.nudge();
        outcome
    }

    fn clear_typed(runtime: &Arc<AppRuntime>, id: &str) -> Result<ChatPressOutcome, Refusal> {
        let flight = Self::flight(runtime, "chat", id)?;
        let mut api = Self::api(runtime, "");
        let outcome = TypedApi(&mut api)
            .clear_typed(id)
            .answered(|record| Self::finish(runtime, record));
        drop(flight);
        let clean = outcome.as_ref().ok().and_then(|out| out.chat_id.clone());
        let need_chips =
            clean.and_then(|id| runtime.write_blocking(ChipsClaimed { id }).ok().flatten());
        if let Some(id) = need_chips {
            Self::ask_chips(runtime, id, false);
        }
        runtime.nudge();
        outcome
    }

    fn undo_typed(
        runtime: &Arc<AppRuntime>,
        id: &str,
        n: i64,
    ) -> Result<ChatPressOutcome, Refusal> {
        let _flight = Self::flight(runtime, "chat", id)?;
        let mut api = Self::api(runtime, "");
        let outcome = TypedApi(&mut api)
            .undo_typed(id, n, |_, chat, token| ChatUndo::run(runtime, chat, token));
        runtime.nudge();
        outcome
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
                    Err(busy) => {
                        let (code, body) = busy.status_and_json();
                        return Ok(Self::draft_reply(code, &body));
                    }
                };
                let req = json!({"chat": chat, "version": version, "anyway": anyway});
                Self::ticket_api(runtime).make(&req, runtime.parts.board())
            }
            DraftPress::Update => {
                let _flight = match Self::flight(runtime, "draft", chat) {
                    Ok(flight) => flight,
                    Err(busy) => {
                        let (code, body) = busy.status_and_json();
                        return Ok(Self::draft_reply(code, &body));
                    }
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
        let _flight = Self::flight(runtime, "needed", id)?;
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
