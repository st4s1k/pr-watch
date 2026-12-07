use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_action::action::{TicketButton, TicketWord};
use prw_store::power::Power;
use prw_types::clock;
use serde_json::{json, Value};

use crate::app::{App, Shared};

type Ask = Query<HashMap<String, String>>;

pub struct TicketRoutes;

impl TicketRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route(
                "/api/tickets",
                get(|app: State<App>| app.0.work(|s| (200, Self::tab(s, None)))),
            )
            .route(
                "/api/tickets/read",
                post(|app: State<App>, body: Option<Json<Value>>| {
                    let now = body.is_some_and(|Json(body)| body["now"] == true);
                    app.0.work(move |s| (200, Self::tab(s, Some(now))))
                }),
            )
            .route("/api/tickets/groups", get(Self::groups))
            .route("/api/tickets/comments", get(Self::comments))
            .route(
                "/api/tickets/jiramoves",
                get(|app: State<App>| app.0.work(|s| (200, Self::moves(s, false)))),
            )
            .route(
                "/api/tickets/jiramoves/read",
                post(|app: State<App>| app.0.work(|s| (200, Self::moves(s, true)))),
            )
            .route(
                "/api/tickets/jiramove",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::JiraMove, app, request)
                }),
            )
            .route(
                "/api/tickets/build",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Build, app, request)
                }),
            )
            .route(
                "/api/tickets/start",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Start, app, request)
                }),
            )
            .route(
                "/api/tickets/mine",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Mine, app, request)
                }),
            )
            .route(
                "/api/tickets/stop",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Stop, app, request)
                }),
            )
            .route(
                "/api/tickets/unclaim",
                post(|app: State<App>, Json(request): Json<Value>| async move {
                    if request["ask"] == true {
                        Self::claim_ask(app, request).await
                    } else {
                        Self::press(TicketWord::Unclaim, app, request).await
                    }
                }),
            )
            .route(
                "/api/tickets/resume",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Resume, app, request)
                }),
            )
            .route(
                "/api/tickets/answer",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Answer, app, request)
                }),
            )
            .route(
                "/api/tickets/mark",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Mark, app, request)
                }),
            )
            .route(
                "/api/tickets/steps",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Steps, app, request)
                }),
            )
            .route(
                "/api/tickets/comment-seen",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::CommentSeen, app, request)
                }),
            )
            .route(
                "/api/tickets/auto",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Auto, app, request)
                }),
            )
            .route(
                "/api/tickets/choose",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Choose, app, request)
                }),
            )
            .route(
                "/api/tickets/question",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Question, app, request)
                }),
            )
            .route(
                "/api/tickets/decision",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Decision, app, request)
                }),
            )
    }

    fn tab(shared: &Shared, read: Option<bool>) -> Value {
        if let Some(at_once) = read {
            shared.with_db(|conn| {
                let check = prw_tickets::Check {
                    state_dir: &shared.state_dir,
                    sessions: shared.parts.sessions(),
                    programs: shared.parts.programs(),
                    claude: shared.parts.claude(),
                    notifier: shared.parts.notifier(),
                    git: None,
                    branches: None,
                    reads: None,
                    now: clock::now(),
                };
                if at_once {
                    check.read_now(conn, shared.parts.board());
                } else {
                    check.opened(conn, shared.parts.board());
                }
            });
        }
        match shared.reader() {
            Ok(conn) => {
                let mut answer =
                    prw_tickets::Tab::answer(&shared.state_dir, &conn, shared.parts.board());
                answer["checking"] = json!(Power::of(&shared.state_dir).checking(clock::now()));
                answer
            }
            Err(why) => json!({"ok": false, "message": why.to_string()}),
        }
    }

    fn moves(shared: &Shared, fresh: bool) -> Value {
        let board = shared.parts.board();
        shared.with_db(|conn| {
            prw_tickets::Statuses {
                state_dir: &shared.state_dir,
                board: board.signed_in().then_some(board),
            }
            .shown(conn, fresh)
        })
    }

    async fn groups(app: State<App>, Query(ask): Ask) -> Response {
        let keys = ask.get("keys").cloned().unwrap_or_default();
        app.0
            .work(move |shared| match shared.reader() {
                Ok(conn) => {
                    let asked: Vec<&str> = keys
                        .split(',')
                        .map(str::trim)
                        .filter(|key| !key.is_empty())
                        .collect();
                    (
                        200,
                        prw_tickets::Tab::groups_of(
                            &shared.state_dir,
                            &conn,
                            shared.parts.board(),
                            &asked,
                        ),
                    )
                }
                Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
            })
            .await
    }

    async fn comments(app: State<App>, Query(ask): Ask) -> Response {
        let key = ask.get("key").cloned().unwrap_or_default();
        app.0
            .work(move |shared| match shared.reader() {
                Ok(conn) => {
                    let board = shared.parts.board();
                    prw_tickets::Comments {
                        key: &key,
                        board: board.signed_in().then_some(board),
                    }
                    .listed(&conn)
                }
                Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
            })
            .await
    }

    async fn claim_ask(app: State<App>, request: Value) -> Response {
        let key = request["key"].as_str().unwrap_or_default().to_string();
        app.0
            .work(move |shared| match shared.reader() {
                Ok(conn) => match prw_tickets::ClaimAsk::of(&conn, &key) {
                    Ok(body) => (200, body),
                    Err(why) => (400, json!({"ok": false, "message": why.to_string()})),
                },
                Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
            })
            .await
    }

    async fn press(word: TicketWord, app: State<App>, request: Value) -> Response {
        app.0
            .work(move |shared| {
                let button = TicketButton::parse(word, &request);
                let key = button.key();
                let outcome = shared.with_db(|conn| {
                    prw_tickets::Press {
                        state_dir: &shared.state_dir,
                        sessions: shared.parts.sessions(),
                        programs: shared.parts.programs(),
                        claude: shared.parts.claude(),
                        notifier: shared.parts.notifier(),
                        git: shared.parts.git(),
                        branches: shared.parts.branches(),
                        reads: shared.parts.reads(),
                        reg: &shared.registry,
                        now: clock::now(),
                    }
                    .run(
                        conn,
                        shared.parts.board(),
                        button,
                        &request["version"],
                    )
                });
                let mut said = json!({"ok": outcome.is_ok(), "answer": Self::tab(shared, None)});
                let line = outcome
                    .as_ref()
                    .map_or_else(ToString::to_string, Clone::clone);
                if outcome.is_err() {
                    prw_core::log::action(&format!(
                        "tickets: {key} {} refused: {line}",
                        word.as_str()
                    ));
                }
                if !line.is_empty() {
                    said["message"] = json!(line);
                }
                let code = match outcome {
                    Ok(_) => 200,
                    Err(prw_tickets::Error::Stale) => 409,
                    Err(_) => 400,
                };
                (code, said)
            })
            .await
    }
}
