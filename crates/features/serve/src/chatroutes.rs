//! The chats' addresses: the chat part (`/api/chat`, its open, send, stop, close, undo and seen), the Ticket chat's line
//! on its card (`/api/ticketchat`) and the New ticket chat's draft, Create and asks (`/api/newticket`). The work is in
//! prw-chat and prw-newticket; these only carry the request in and the answer out.
use std::collections::HashMap;

use axum::extract::{DefaultBodyLimit, Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_chat::api::Api;
use prw_chat::view::View;
use prw_core::chat::{Chat, TICKET};
use prw_core::clock;
use prw_core::store::Connection;
use prw_newticket::api::NewTicketApi;
use prw_tickets::CommentSeen;
use serde_json::{json, Value};

use crate::app::{App, Shared};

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
                // a new Jira comment on the ticket is the first message of its chat, and seen
                if let (TICKET, Some(key), Some(id)) = (
                    request["spec"].as_str().unwrap_or(""),
                    request["args"]["key"].as_str(),
                    opened.1["chat"]["id"].as_str(),
                ) {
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

    /// What you type in the Ticket chat while the story's session asks is its answer, word for word, as My tickets' card
    /// sends it; any other message is the chat's own.
    fn ticket_answer(
        shared: &Shared,
        conn: &mut Connection,
        request: &Value,
        now: i64,
    ) -> Option<(u16, Value)> {
        let chat = Chat::get(conn, request["id"].as_str()?).filter(|chat| chat.spec == TICKET)?;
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

    async fn send(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let now = clock::now();
                Self::ticket_answer(shared, conn, &request, now)
                    .unwrap_or_else(|| Api::new(&shared.state_dir, conn, now).send(&request))
            })
            .await
    }

    async fn stop(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Api::new(&shared.state_dir, conn, clock::now()).stop(&request)
            })
            .await
    }

    async fn close(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Api::new(&shared.state_dir, conn, clock::now()).close(&request)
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
