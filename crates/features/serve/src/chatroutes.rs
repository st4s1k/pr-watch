use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_chat::api::Api;
use prw_chat::session::ChatSession;
use prw_chat::view::View;
use prw_core::chat::Chat;
use prw_core::claudecli::ClaudeCli;
use prw_core::clock;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::store::Connection;
use prw_newticket::api::NewTicketApi;
use prw_reads::cardtext::CardText;
use prw_tickets::{CommentSeen, Others};
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::cardsources::CardSources;
use crate::chatundo::ChatUndo;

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
                let view = View::of(&shared.state_dir, conn);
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
                let opened = Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    now,
                )
                .open(&request, "");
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
            CardText::of(&CardSources::of(&shared.state_dir))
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

    async fn send(app: State<App>, Json(request): Json<Value>) -> Response {
        let card = Self::card_of(&app, &request).await;
        app.0
            .on_db(move |shared, conn| {
                let now = clock::now();
                Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    now,
                )
                .with_card(&card)
                .send(&request)
            })
            .await
    }

    async fn widget(app: State<App>, Json(request): Json<Value>) -> Response {
        let card = Self::card_of(&app, &request).await;
        app.0
            .on_db(move |shared, conn| {
                Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .with_card(&card)
                .widget_action(&request)
            })
            .await
    }

    async fn widget_close(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .widget_close(&request)
            })
            .await
    }

    fn finish(shared: &Shared, conn: &Connection, request: &Value) {
        let Some(chat) = request["id"].as_str().and_then(|id| Chat::get(conn, id)) else {
            return;
        };
        let sessions = SessionHost::new(&shared.state_dir);
        let Some(record) = ChatSession::of(
            &shared.state_dir,
            &sessions,
            &HostPrograms,
            &ClaudeCli,
            &HostNotifier,
            &chat,
        )
        .unfinished(conn) else {
            return;
        };
        let state_dir = shared.state_dir.clone();
        tokio::task::spawn_blocking(move || {
            ChatSession::finish(
                &state_dir,
                &SessionHost::new(&state_dir),
                &HostPrograms,
                &record,
            );
        });
    }

    async fn stop(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .stop(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn close(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .close(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn clear(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let answer = Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .clear(&request);
                Self::finish(shared, conn, &request);
                answer
            })
            .await
    }

    async fn undo(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .undo(&request, |conn, chat, token| {
                    ChatUndo::run(shared, conn, chat, token)
                })
            })
            .await
    }

    async fn seen(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                Api::new(
                    &shared.state_dir,
                    &SessionHost::new(&shared.state_dir),
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .seen(&request)
            })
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
                (200, View::of(&shared.state_dir, conn).ticket_chats(&wanted))
            })
            .await
    }

    async fn draft(app: State<App>, Query(ask): Ask) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .read(&json!({"chat": ask.get("chat")}))
            })
            .await
    }

    async fn create(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let jira = Jira::open(&shared.state_dir);
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .make(&request, jira.as_ref().map(|jira| jira as &dyn JiraRest))
            })
            .await
    }

    async fn update(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let jira = Jira::open(&shared.state_dir);
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .change(&request, jira.as_ref().map(|jira| jira as &dyn JiraRest))
            })
            .await
    }

    async fn unlink(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .unlink(&request)
            })
            .await
    }

    async fn title(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .title(&request)
            })
            .await
    }

    async fn needed(app: State<App>) -> Response {
        app.0
            .on_db(|shared, conn| {
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .needed()
            })
            .await
    }

    async fn needed_open(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .needed_open(&request)
            })
            .await
    }

    async fn needed_dismiss(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .on_db(move |shared, conn| {
                let sessions = SessionHost::new(&shared.state_dir);
                NewTicketApi::new(
                    &shared.state_dir,
                    &sessions,
                    &HostPrograms,
                    &ClaudeCli,
                    &HostNotifier,
                    conn,
                    clock::now(),
                )
                .dismiss(&request)
            })
            .await
    }
}
