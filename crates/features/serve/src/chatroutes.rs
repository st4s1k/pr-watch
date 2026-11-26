//! The chats' addresses: the chat part (`/api/chat`, its open, send, stop, close, undo and seen), the Ticket chat's line
//! on its card (`/api/ticketchat`) and the New ticket chat's draft, Create and asks (`/api/newticket`). The work is in
//! prw-chat and prw-newticket; these only carry the request in and the answer out.
use std::collections::HashMap;

use axum::extract::{DefaultBodyLimit, Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_chat::api::Api;
use prw_chat::session::ChatSession;
use prw_chat::view::View;
use prw_core::chat::Chat;
use prw_core::clock;
use prw_core::store::Connection;
use prw_newticket::api::NewTicketApi;
use prw_reads::cardtext::CardText;
use prw_tickets::CommentSeen;
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::cardsources::CardSources;

type Ask = Query<HashMap<String, String>>;

/// The chats' addresses.
pub struct ChatRoutes;

impl ChatRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/chat", get(Self::read))
            .route("/api/chat/open", post(Self::open))
            // files go with a message, up to 8 MB each and any number: the request is no smaller than they are
            .route(
                "/api/chat/send",
                post(Self::send).layer(DefaultBodyLimit::disable()),
            )
            .route("/api/chat/stop", post(Self::stop))
            .route("/api/chat/close", post(Self::close))
            .route("/api/chat/undo", post(Self::undo))
            .route("/api/chat/seen", post(Self::seen))
            .route("/api/ticketchat", get(Self::ticket_chats))
            .route("/api/newticket/draft", get(Self::draft))
            .route("/api/newticket/create", post(Self::create))
            .route("/api/newticket/update", post(Self::update))
            .route("/api/newticket/unlink", post(Self::unlink))
            .route("/api/newticket/title", post(Self::title))
            .route("/api/newticket/needed", get(Self::needed))
            .route("/api/newticket/needed/open", post(Self::needed_open))
            .route("/api/newticket/needed/dismiss", post(Self::needed_dismiss))
    }

    async fn read(app: State<App>, Query(ask): Ask) -> Response {
        app.0
            .on_db(move |_, conn| {
                let since = ask
                    .get("since")
                    .and_then(|since| since.parse().ok())
                    .unwrap_or(0);
                View::of(conn).read(
                    ask.get("id").map_or("", String::as_str),
                    since,
                    clock::now(),
                )
            })
            .await
    }

    async fn open(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let now = clock::now();
                let opened = Api::new(&shared.state_dir, conn, now).open(&request, "");
                let chat = opened.1["chat"]["id"]
                    .as_str()
                    .and_then(|id| Chat::get(conn, id));
                if let Some((id, key)) = chat
                    .as_ref()
                    .and_then(|chat| Some((&chat.id, chat.ticket()?)))
                {
                    CommentSeen {
                        reg: &shared.registry,
                        key,
                        now,
                    }
                    .into_chat(conn, id);
                }
                opened
            })
            .await
    }

    fn ticket_answer(
        shared: &Shared,
        conn: &mut Connection,
        request: &Value,
        now: i64,
    ) -> Option<(u16, Value)> {
        let chat = Chat::get(conn, request["id"].as_str()?)?;
        let text = request["text"]
            .as_str()
            .filter(|text| !text.trim().is_empty())?;
        let messages = Chat::messages(conn, &chat.id, 0);
        let asked = messages.iter().rev().find(|one| one["kind"] == "ask")?;
        let key = asked["fields"]["key"].as_str()?;
        let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let open = prw_tickets::question::Question::asked(conn, key)
            .filter(|open| *open == line(asked["text"].as_str().unwrap_or("")))?;
        let _ = open;
        let said = prw_tickets::Answer { key, text }.send(
            &shared.state_dir,
            &shared.registry,
            conn,
            &Value::Null,
            now,
        );
        Some(match said {
            Ok(message) => {
                let n = Chat::add(conn, &chat.id, "you", "say", text, &json!({}), now).unwrap_or(0);
                (
                    200,
                    json!({"ok": true, "message": message, "messages": Chat::messages(conn, &chat.id, n - 1)}),
                )
            }
            Err(why) => (409, json!({"ok": false, "message": why.to_string()})),
        })
    }

    fn card_text(shared: &Shared, id: &str) -> String {
        let Ok(conn) = shared.reader() else {
            return String::new();
        };
        let Some(chat) = Chat::get(&conn, id) else {
            return String::new();
        };
        if ChatSession::live(&conn, &chat).is_some() {
            return String::new();
        }
        let Some(target) = chat.card() else {
            return String::new();
        };
        CardText::of(&CardSources::of(&shared.state_dir))
            .text(target, clock::now())
            .unwrap_or_default()
    }

    async fn card_of(app: &State<App>, request: &Value) -> String {
        let shared = app.shared.clone();
        let id = request["id"].as_str().unwrap_or("").to_string();
        tokio::task::spawn_blocking(move || Self::card_text(&shared, &id))
            .await
            .unwrap_or_default()
    }

    async fn send(app: State<App>, Json(request): Json<Value>) -> Response {
        let card = Self::card_of(&app, &request).await;
        app.0
            .on_db(move |shared, conn| {
                let now = clock::now();
                Self::ticket_answer(shared, conn, &request, now).unwrap_or_else(|| {
                    Api::new(&shared.state_dir, conn, now)
                        .with_card(&card)
                        .send(&request)
                })
            })
            .await
    }

    fn finish(shared: &Shared, conn: &Connection, request: &Value) {
        let Some(chat) = request["id"].as_str().and_then(|id| Chat::get(conn, id)) else {
            return;
        };
        let Some(record) = ChatSession::of(&shared.state_dir, &chat).unfinished(conn) else {
            return;
        };
        let state_dir = shared.state_dir.clone();
        tokio::task::spawn_blocking(move || ChatSession::finish(&state_dir, &record));
    }

    async fn stop(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Api::new(&shared.state_dir, conn, clock::now()).stop(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn close(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Api::new(&shared.state_dir, conn, clock::now()).close(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn undo(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Api::new(&shared.state_dir, conn, clock::now()).undo(&request, NewTicketApi::undo)
            })
            .await
    }

    async fn seen(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Api::new(&shared.state_dir, conn, clock::now()).seen(&request)
            })
            .await
    }

    async fn ticket_chats(app: State<App>, Query(ask): Ask) -> Response {
        app.0
            .on_db(move |_, conn| {
                let keys = ask.get("keys").cloned().unwrap_or_default();
                let wanted: Vec<&str> = keys
                    .split(',')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .collect();
                (200, View::of(conn).ticket_chats(&wanted))
            })
            .await
    }

    async fn draft(app: State<App>, Query(ask): Ask) -> Response {
        app.0
            .on_db(move |shared, conn| {
                NewTicketApi::new(&shared.state_dir, conn, clock::now())
                    .read(&json!({"chat": ask.get("chat")}))
            })
            .await
    }

    async fn create(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                NewTicketApi::new(&shared.state_dir, conn, clock::now()).make(&request)
            })
            .await
    }

    async fn update(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                NewTicketApi::new(&shared.state_dir, conn, clock::now()).change(&request)
            })
            .await
    }

    async fn unlink(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                NewTicketApi::new(&shared.state_dir, conn, clock::now()).unlink(&request)
            })
            .await
    }

    async fn title(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                NewTicketApi::new(&shared.state_dir, conn, clock::now()).title(&request)
            })
            .await
    }

    async fn needed(app: State<App>) -> Response {
        app.0
            .on_db(|shared, conn| NewTicketApi::new(&shared.state_dir, conn, clock::now()).needed())
            .await
    }

    async fn needed_open(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                NewTicketApi::new(&shared.state_dir, conn, clock::now()).needed_open(&request)
            })
            .await
    }

    async fn needed_dismiss(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                NewTicketApi::new(&shared.state_dir, conn, clock::now()).dismiss(&request)
            })
            .await
    }
}
