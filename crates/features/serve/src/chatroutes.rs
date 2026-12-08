use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_chat::api::Api;
use prw_chat::session::{ChatSession, Typing};
use prw_chat::view::View;
use prw_core::log;
use prw_newticket::api::NewTicketApi;
use prw_reads::cardtext::CardText;
use prw_store::chat::Chat;
use prw_store::store::Connection;
use prw_tickets::{CommentSeen, Others};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::cardsources::CardSources;
use crate::chatundo::ChatUndo;
use crate::parts::ServeParts;

type Ask = Query<HashMap<String, String>>;

pub struct ChatRoutes;

impl ChatRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/chat", get(Self::read))
            .route("/api/chat/open", post(Self::open))
            .route(
                "/api/chat/send",
                post(Self::send).layer(DefaultBodyLimit::disable()),
            )
            .route("/api/chat/stop", post(Self::stop))
            .route("/api/chat/model", post(Self::model))
            .route("/api/chat/close", post(Self::close))
            .route("/api/chat/clear", post(Self::clear))
            .route("/api/chat/undo", post(Self::undo))
            .route("/api/chat/seen", post(Self::seen))
            .route("/api/chat/widget", post(Self::widget))
            .route("/api/chat/widget/close", post(Self::widget_close))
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
            .on_db(move |shared, conn| {
                let since = ask
                    .get("since")
                    .and_then(|since| since.parse().ok())
                    .unwrap_or(0);
                let id = ask.get("id").map_or("", String::as_str);
                let view = View::of(&shared.state_dir, conn, shared.parts.board());
                let (code, mut body) = view.read(id, since, clock::now());
                let carded = Chat::get(conn, id)
                    .filter(|chat| chat.args["key"].is_string() || chat.args["pr"].is_string());
                if let Some(chat) = carded {
                    if let Some(key) = chat.args["key"].as_str() {
                        let asked = chat.args["question"].as_str();
                        if Others::waits(conn, key, asked) {
                            body["waits"] = json!(true);
                        }
                    }
                }
                (code, body)
            })
            .await
    }

    async fn open(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let now = clock::now();
                let opened = Self::api(shared, conn, now).open(&request, "");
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
        let asked = chat.args["key"]
            .as_str()
            .zip(chat.args["question"].as_str())
            .and_then(|(key, id)| Others::question_text(&conn, key, id));
        let card = chat.card().and_then(|target| {
            CardText::of(&CardSources::of(&shared.state_dir, &*shared.parts))
                .text(target, clock::now())
                .ok()
        });
        [asked, card]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    async fn card_of(app: &State<App>, request: &Value) -> String {
        let shared = Arc::clone(&app.shared);
        let id = request["id"].as_str().unwrap_or("").to_string();
        tokio::task::spawn_blocking(move || Self::card_text(&shared, &id))
            .await
            .unwrap_or_default()
    }

    fn api<'a>(shared: &'a Shared, conn: &'a mut Connection, now: i64) -> Api<'a> {
        Api::new(
            &shared.state_dir,
            shared.parts.sessions(),
            shared.parts.programs(),
            shared.parts.claude(),
            shared.parts.notifier(),
            conn,
            now,
        )
    }

    fn new_ticket<'a>(shared: &'a Shared, conn: &'a mut Connection) -> NewTicketApi<'a> {
        NewTicketApi::new(
            &shared.state_dir,
            shared.parts.sessions(),
            shared.parts.programs(),
            shared.parts.claude(),
            shared.parts.notifier(),
            conn,
            clock::now(),
        )
    }

    async fn send(app: State<App>, Json(request): Json<Value>) -> Response {
        let card = Self::card_of(&app, &request).await;
        app.0
            .on_db(move |shared, conn| {
                let (answer, typing) = Self::api(shared, conn, clock::now())
                    .with_card(&card)
                    .send(&request);
                if let Some(typing) = typing {
                    Self::type_after(shared, conn, &request, card, typing);
                }
                answer
            })
            .await
    }

    fn type_after(
        shared: &Shared,
        conn: &mut Connection,
        request: &Value,
        card: String,
        typing: Typing,
    ) {
        let id = request["id"].as_str().unwrap_or("").to_string();
        let mut own = match shared.reader() {
            Ok(own) => own,
            Err(why) => return Self::not_typed(conn, &id, &why),
        };
        let state_dir = shared.state_dir.clone();
        let parts = Arc::clone(&shared.parts);
        shared.typer.push(move || {
            let Some(chat) = Chat::get(&own, &id) else {
                return Self::not_typed(&mut own, &id, &"the chat could not be read");
            };
            let typed = Self::session_of(&state_dir, &*parts, &chat)
                .with_card(&card)
                .type_after(&mut own, &typing, clock::now());
            if let Err(why) = typed {
                log::action(&format!("chat {id}: {why}"));
            }
        });
    }

    fn not_typed(conn: &mut Connection, id: &str, why: &dyn std::fmt::Display) {
        log::action(&format!("chat {id}: {why}"));
        ChatSession::not_taken(conn, id, why, clock::now());
    }

    fn session_of<'a>(
        state_dir: &'a StateDir,
        parts: &'a dyn ServeParts,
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

    async fn widget(app: State<App>, Json(request): Json<Value>) -> Response {
        let card = Self::card_of(&app, &request).await;
        app.0
            .on_db(move |shared, conn| {
                Self::api(shared, conn, clock::now())
                    .with_card(&card)
                    .widget_action(&request)
            })
            .await
    }

    async fn widget_close(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| Self::api(shared, conn, clock::now()).widget_close(&request))
            .await
    }

    fn finish(shared: &Shared, conn: &Connection, request: &Value) {
        let Some(chat) = request["id"].as_str().and_then(|id| Chat::get(conn, id)) else {
            return;
        };
        let Some(record) =
            Self::session_of(&shared.state_dir, &*shared.parts, &chat).unfinished(conn)
        else {
            return;
        };
        let state_dir = shared.state_dir.clone();
        let parts = Arc::clone(&shared.parts);
        tokio::task::spawn_blocking(move || {
            ChatSession::finish(&state_dir, parts.sessions(), parts.programs(), &record);
        });
    }

    async fn stop(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Self::api(shared, conn, clock::now()).stop(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn model(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| Self::api(shared, conn, clock::now()).model(&request))
            .await
    }

    async fn close(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Self::api(shared, conn, clock::now()).close(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn clear(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Self::api(shared, conn, clock::now()).clear(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn undo(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Self::api(shared, conn, clock::now()).undo(&request, |conn, chat, token| {
                    ChatUndo::run(shared, conn, chat, token)
                })
            })
            .await
    }

    async fn seen(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| Self::api(shared, conn, clock::now()).seen(&request))
            .await
    }

    async fn ticket_chats(app: State<App>, Query(ask): Ask) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let keys = ask.get("keys").cloned().unwrap_or_default();
                let wanted: Vec<&str> = keys
                    .split(',')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .collect();
                (
                    200,
                    View::of(&shared.state_dir, conn, shared.parts.board()).ticket_chats(&wanted),
                )
            })
            .await
    }

    async fn draft(app: State<App>, Query(ask): Ask) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Self::new_ticket(shared, conn).read(&json!({"chat": ask.get("chat")}))
            })
            .await
    }

    async fn create(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Self::new_ticket(shared, conn).make(&request, shared.parts.board())
            })
            .await
    }

    async fn update(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Self::new_ticket(shared, conn).change(&request, shared.parts.board())
            })
            .await
    }

    async fn unlink(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| Self::new_ticket(shared, conn).unlink(&request))
            .await
    }

    async fn title(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| Self::new_ticket(shared, conn).title(&request))
            .await
    }

    async fn needed(app: State<App>) -> Response {
        app.0
            .on_db(|shared, conn| Self::new_ticket(shared, conn).needed())
            .await
    }

    async fn needed_open(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| Self::new_ticket(shared, conn).needed_open(&request))
            .await
    }

    async fn needed_dismiss(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| Self::new_ticket(shared, conn).dismiss(&request))
            .await
    }
}
