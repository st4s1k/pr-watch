use std::collections::HashMap;
use std::sync::Arc;

use prw_chat::api::Api;
use prw_chat::chips::Chips;
use prw_chat::session::{ChatSession, PreparedTyping, Typing};
use prw_chat::view::View;
use prw_core::log;
use prw_newticket::api::NewTicketApi;
use prw_reads::cardtext::CardText;
use prw_store::chat::Chat;
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_tickets::question::Question;
use prw_tickets::{CommentSeen, Others, TicketRun};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cardsources::CardSources;
use crate::chatundo::ChatUndo;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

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

    pub fn open(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let registry: Arc<Registry> = Arc::clone(&runtime.registry);
        let body = request.clone();
        let opened = runtime.write_blocking(move |conn| {
            let now = clock::now();
            let opened = Self::api(&state_dir, &*parts, conn, now).open(&body, "");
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
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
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
            let prep_rt = Arc::clone(&rt);
            let prep_id = id.clone();
            let prepared = rt.write_blocking(move |conn| {
                let chat = Chat::get(conn, &prep_id)?;
                Chips::prepare_claimed(
                    &prep_rt.state_dir,
                    conn,
                    &chat,
                    &card,
                    clock::now(),
                    prep_rt.parts.claude(),
                    prep_rt.parts.notifier(),
                )
            });
            let Ok(Some(prepared)) = prepared else {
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
            let _ = rt.write_blocking(move |conn| Chips::keep(conn, &id, &lines, clock::now()));
        });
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

    fn api<'a>(
        state_dir: &'a StateDir,
        parts: &'a dyn BackendParts,
        conn: &'a mut Db,
        now: i64,
    ) -> Api<'a> {
        Api::new(
            state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
            conn,
            now,
        )
    }

    fn new_ticket<'a>(
        state_dir: &'a StateDir,
        parts: &'a dyn BackendParts,
        conn: &'a mut Db,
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

    pub fn send(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let id = request["id"].as_str().unwrap_or("").to_string();
        let card = Self::card_text(runtime, &id);
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        let rt = Arc::clone(runtime);
        let registry: Arc<Registry> = Arc::clone(&runtime.registry);
        let chat_id = id.clone();
        let sent = runtime.write_blocking(move |conn| {
            let (answer, typing) = Self::api(&state_dir, &*parts, conn, clock::now())
                .with_card(&card)
                .send(&body);
            if answer.0 == 200 {
                let run = parts.ticket_run(&state_dir, None);
                Self::reply_answers(&registry, &run, conn, &chat_id, &body);
            }
            (answer, typing, card)
        });
        match sent {
            Ok((answer, typing, card)) => {
                if let Some(typing) = typing {
                    Self::type_after(&rt, id, card, typing);
                }
                answer
            }
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    fn reply_answers(reg: &Registry, run: &TicketRun<'_>, conn: &mut Db, id: &str, body: &Value) {
        let text = body["text"].as_str().unwrap_or("").trim();
        let replies = !text.is_empty() && !text.starts_with('/');
        if !replies || Chat::get(conn, id).is_none_or(|chat| chat.ticket().is_none()) {
            return;
        }
        if let Err(why) = Question::replied_in(reg, conn, run, id, clock::now()) {
            log::action(&format!("chat {id}: {why}"));
        }
    }

    fn type_after(runtime: &Arc<AppRuntime>, id: String, card: String, typing: Typing) {
        let rt = Arc::clone(runtime);
        runtime.typer.push(move || {
            let prep_rt = Arc::clone(&rt);
            let prep_id = id.clone();
            let prep_card = card.clone();
            let prepared = rt.write_blocking(move |own| {
                let Some(chat) = Chat::get(own, &prep_id) else {
                    Self::not_typed(own, &prep_id, &"the chat could not be read");
                    return None;
                };
                match Self::session_of(&prep_rt.state_dir, &*prep_rt.parts, &chat)
                    .with_card(&prep_card)
                    .prepare_type_after(own, &typing, clock::now())
                {
                    Ok(PreparedTyping::Done) => None,
                    Ok(prepared) => Some((chat, prepared)),
                    Err(why) => {
                        log::action(&format!("chat {prep_id}: {why}"));
                        None
                    }
                }
            });
            let Ok(Some((chat, prepared))) = prepared else {
                if let Err(why) = prepared {
                    log::action(&format!("chat: {why}"));
                }
                return;
            };
            let outcome = ChatSession::send_prepared(rt.parts.sessions(), &prepared);
            let done_rt = Arc::clone(&rt);
            let finish = rt.write_blocking(move |own| {
                if let Err(why) = Self::session_of(&done_rt.state_dir, &*done_rt.parts, &chat)
                    .with_card(&card)
                    .finish_type_after(own, prepared, outcome, clock::now())
                {
                    log::action(&format!("chat {id}: {why}"));
                }
            });
            if let Err(why) = finish {
                log::action(&format!("chat: {why}"));
            }
        });
    }

    fn not_typed(conn: &mut Db, id: &str, why: &dyn std::fmt::Display) {
        log::action(&format!("chat {id}: {why}"));
        ChatSession::not_taken(conn, id, why, clock::now());
    }

    fn session_of<'a>(
        state_dir: &'a StateDir,
        parts: &'a dyn BackendParts,
        chat: &'a Chat,
    ) -> ChatSession<'a> {
        ChatSession::of(
            state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
            chat,
        )
    }

    pub fn widget(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let id = request["id"].as_str().unwrap_or("");
        let card = Self::card_text(runtime, id);
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::api(&state_dir, &*parts, conn, clock::now())
                    .with_card(&card)
                    .widget_action(&body)
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn widget_close(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::api(&state_dir, &*parts, conn, clock::now()).widget_close(&body)
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    fn finish(runtime: &AppRuntime, conn: &Db, request: &Value) {
        let Some(chat) = request["id"].as_str().and_then(|id| Chat::get(conn, id)) else {
            return;
        };
        let Some(record) =
            Self::session_of(&runtime.state_dir, &*runtime.parts, &chat).unfinished(conn)
        else {
            return;
        };
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        runtime.tokio.spawn_blocking(move || {
            ChatSession::finish(&state_dir, parts.sessions(), parts.programs(), &record);
        });
    }

    pub fn stop(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let rt = Arc::clone(runtime);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                let answer = Self::api(&rt.state_dir, &*rt.parts, conn, clock::now()).stop(&body);
                Self::finish(&rt, conn, &body);
                answer
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn model(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let id = request["id"].as_str().unwrap_or("");
        let card = Self::card_text_when(runtime, id, true);
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::api(&state_dir, &*parts, conn, clock::now())
                    .with_card(&card)
                    .model(&body)
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn close(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let rt = Arc::clone(runtime);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                let answer = Self::api(&rt.state_dir, &*rt.parts, conn, clock::now()).close(&body);
                Self::finish(&rt, conn, &body);
                answer
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn clear(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let rt = Arc::clone(runtime);
        let body = request.clone();
        let cleared = runtime.write_blocking(move |conn| {
            let answer = Self::api(&rt.state_dir, &*rt.parts, conn, clock::now()).clear(&body);
            Self::finish(&rt, conn, &body);
            let need_chips = answer.1["chat"]["id"]
                .as_str()
                .and_then(|id| Chat::get(conn, id))
                .filter(|chat| Chips::claim(conn, chat))
                .map(|chat| chat.id);
            (answer, need_chips)
        });
        match cleared {
            Ok((answer, need_chips)) => {
                if let Some(id) = need_chips {
                    Self::ask_chips(runtime, id, false);
                }
                answer
            }
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn undo(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let registry: Arc<Registry> = Arc::clone(&runtime.registry);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::api(&state_dir, &*parts, conn, clock::now()).undo(
                    &body,
                    |conn, chat, token| {
                        ChatUndo::run(&state_dir, &registry, &*parts, conn, chat, token)
                    },
                )
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn seen(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::api(&state_dir, &*parts, conn, clock::now()).seen(&body)
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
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
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::new_ticket(&state_dir, &*parts, conn).make(&body, parts.board())
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn update(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::new_ticket(&state_dir, &*parts, conn).change(&body, parts.board())
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn unlink(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| Self::new_ticket(&state_dir, &*parts, conn).unlink(&body))
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn title(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| Self::new_ticket(&state_dir, &*parts, conn).title(&body))
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn discard(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| Self::new_ticket(&state_dir, &*parts, conn).discard(&body))
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn needed(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        let Ok(mut conn) = Store::open_read(&state_dir.db()) else {
            return (500, json!({"ok": false, "message": "the read broke"}));
        };
        Self::new_ticket(state_dir, parts, &mut conn).needed()
    }

    pub fn needed_open(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Self::new_ticket(&state_dir, &*parts, conn).needed_open(&body)
            })
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }

    pub fn needed_dismiss(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let state_dir = runtime.state_dir.clone();
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| Self::new_ticket(&state_dir, &*parts, conn).dismiss(&body))
            .unwrap_or_else(|why| (500, json!({"ok": false, "message": why.to_string()})))
    }
}
