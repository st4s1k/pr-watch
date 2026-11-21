//! My tickets' addresses: the tab's answer, its groups and comments, and Settings › Tickets › Jira moves. They read the
//! kept read of Jira; only the tab opening (`/read`), the comments and a Move reach Jira, on a thread of their own (the
//! Jira client blocks).
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::clock;
use prw_core::power::Power;
use serde_json::{json, Value};

use crate::app::{App, Shared};

use prw_tickets::ticket::Ticket;

type Ask = Query<HashMap<String, String>>;

/// The addresses of My tickets.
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
            .route("/api/tickets/jiramove", post(Self::jiramove))
            .route("/api/tickets/build", post(Self::build))
            .route("/api/tickets/start", post(Self::start))
            .route("/api/tickets/mine", post(Self::mine))
            .route("/api/tickets/stop", post(Self::stop))
            .route("/api/tickets/unclaim", post(Self::unclaim))
            .route("/api/tickets/resume", post(Self::resume))
            .route("/api/tickets/answer", post(Self::answer))
            .route("/api/tickets/mark", post(Self::mark))
            .route("/api/tickets/comment-seen", post(Self::comment_seen))
            .route("/api/tickets/auto", post(Self::auto))
            .route("/api/tickets/choose", post(Self::choose))
            .route("/api/tickets/question", post(Self::question))
            .route("/api/tickets/decision", post(Self::decision))
    }

    /// The tab's answer; with `read` set, Jira read first: when its read is older than one minute, or at once for `Some(true)` (the round arrow).
    fn tab(shared: &Shared, read: Option<bool>) -> Value {
        if let Some(at_once) = read {
            shared.with_db(|conn| {
                let check = prw_tickets::Check {
                    state_dir: &shared.state_dir,
                    now: clock::now(),
                };
                if at_once {
                    check.read_now(conn);
                } else {
                    check.opened(conn);
                }
            });
        }
        match shared.reader() {
            Ok(conn) => {
                let mut answer = prw_tickets::Tab::answer(&shared.state_dir, &conn);
                answer["checking"] = json!(Power::of(&shared.state_dir).checking(clock::now()));
                answer
            }
            Err(why) => json!({"ok": false, "message": why.to_string()}),
        }
    }

    fn moves(shared: &Shared, fresh: bool) -> Value {
        shared.with_db(|conn| {
            prw_tickets::Statuses {
                state_dir: &shared.state_dir,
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
                        prw_tickets::Tab::groups_of(&shared.state_dir, &conn, &asked),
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
                Ok(conn) => prw_tickets::Comments {
                    state_dir: &shared.state_dir,
                    key: &key,
                }
                .listed(&conn),
                Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
            })
            .await
    }

    /// Move or Not now on a row's question: {"key", "point", "yes"}.
    async fn jiramove(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let text = |name: &str| request[name].as_str().unwrap_or("").to_string();
                let (ok, message) = shared.with_db(|conn| {
                    prw_tickets::Moves {
                        state_dir: &shared.state_dir,
                    }
                    .answer(
                        &shared.registry,
                        conn,
                        &text("key"),
                        &text("point"),
                        request["yes"] == true,
                    )
                });
                let mut said = json!({"ok": ok, "answer": Self::tab(shared, None)});
                if !message.is_empty() {
                    said["message"] = json!(message);
                }
                (200, said)
            })
            .await
    }

    /// A click of the card: `act` on the registry and the kept state; the tab after it, or the one line that refused it
    /// ("This ticket changed: reload" is a 409). Every refusal leaves a line in actions.log, under the act's `name`.
    async fn click(
        app: State<App>,
        name: &'static str,
        request: Value,
        act: impl FnOnce(
                &Shared,
                &prw_core::table::Registry,
                &mut prw_core::store::Connection,
                &Value,
            ) -> Result<String, prw_tickets::Error>
            + Send
            + 'static,
    ) -> Response {
        let registry = app.shared.registry.clone();
        app.0
            .work(move |shared| {
                let outcome = shared.with_db(|conn| act(shared, &registry, conn, &request));
                let mut said = json!({"ok": outcome.is_ok(), "answer": Self::tab(shared, None)});
                let line = outcome
                    .as_ref()
                    .map_or_else(ToString::to_string, Clone::clone);
                if outcome.is_err() {
                    let key = Self::key_of(&request);
                    prw_core::log::action(&format!("tickets: {key} {name} refused: {line}"));
                }
                if !line.is_empty() {
                    said["message"] = json!(line);
                }
                let stale = matches!(outcome, Err(prw_tickets::Error::Stale));
                (
                    if outcome.is_ok() {
                        200
                    } else if stale {
                        409
                    } else {
                        400
                    },
                    said,
                )
            })
            .await
    }

    fn key_of(request: &Value) -> String {
        request["key"].as_str().unwrap_or("").to_string()
    }

    /// Start: {"key", "version", "full"}: the repo picked, a checkout of its own, the plan session; "full", when unlike the
    /// top Fully automatic switch, is the ticket's own choice.
    async fn start(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "start", request, |shared, registry, conn, request| {
            let key = Self::key_of(request);
            prw_tickets::StoryStart {
                state_dir: &shared.state_dir,
                reg: registry,
                now: clock::now(),
            }
            .start(conn, &key, &request["version"], request["full"].as_bool())
        })
        .await
    }

    /// Start in my session: {"key"}: your own session opens on the ticket, in your folder of its repo.
    async fn mine(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "mine", request, |shared, registry, conn, request| {
            prw_tickets::MySession {
                state_dir: &shared.state_dir,
            }
            .start(registry, conn, &Self::key_of(request), clock::now())
        })
        .await
    }

    /// The card's Fully automatic switch: {"key", "on"}.
    async fn auto(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "auto", request, |_, _, conn, request| {
            prw_tickets::AutoFix::flip(conn, &Self::key_of(request), request["on"] == true)
        })
        .await
    }

    /// A choice of the dialog open in the session's window: {"key", "id", "question", "choice"}.
    async fn choose(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "choose", request, |shared, _, conn, request| {
            prw_tickets::Dialog::choose(&shared.state_dir, conn, &Self::key_of(request), request)
        })
        .await
    }

    /// Stop: {"key", "version"}: its sessions end; its branch, folder and plan stay.
    async fn stop(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "stop", request, |shared, registry, conn, request| {
            prw_tickets::StoryStart {
                state_dir: &shared.state_dir,
                reg: registry,
                now: clock::now(),
            }
            .stop(conn, &Self::key_of(request), &request["version"])
        })
        .await
    }

    /// Give back: {"key"}: your claim goes. With a PR of yours the ticket goes to PR open; with none it is planned again.
    async fn unclaim(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(
            app,
            "unclaim",
            request,
            |shared, registry, conn, request| {
                prw_tickets::Claims::unclaim(
                    &shared.state_dir,
                    registry,
                    conn,
                    &Self::key_of(request),
                    clock::now(),
                )
            },
        )
        .await
    }

    /// Resume: {"key", "version"}: a stopped ticket's conversation goes on with its memory.
    async fn resume(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "resume", request, |shared, registry, conn, request| {
            Ticket::of(conn, &Self::key_of(request)).resume(
                &shared.state_dir,
                registry,
                conn,
                &request["version"],
                clock::now(),
            )
        })
        .await
    }

    /// Send under a question: {"key", "text", "version"}.
    async fn answer(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "answer", request, |shared, registry, conn, request| {
            let text = request["text"].as_str().unwrap_or("");
            prw_tickets::Answer {
                key: &Self::key_of(request),
                text,
            }
            .send(
                &shared.state_dir,
                registry,
                conn,
                &request["version"],
                clock::now(),
            )
        })
        .await
    }

    /// The card's Accept, Write your own and Accept all on a round of questions: {"key", "marks": [{"n", "accept" | "text" |
    /// "clear"}]}. The round goes to the session as one message with the last answer.
    async fn mark(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "mark", request, |shared, registry, conn, request| {
            let marks = request["marks"].as_array().map_or(&[][..], Vec::as_slice);
            prw_tickets::Round::press(
                &shared.state_dir,
                registry,
                conn,
                &Self::key_of(request),
                marks,
                clock::now(),
            )
        })
        .await
    }

    /// The press on a new comment's link: {"key"}. The comment is seen and the row is no longer amber.
    async fn comment_seen(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(
            app,
            "comment-seen",
            request,
            |_, registry, conn, request| {
                let key = Self::key_of(request);
                prw_tickets::CommentSeen {
                    reg: registry,
                    key: &key,
                    now: clock::now(),
                }
                .press(conn)
                .map(|()| String::new())
            },
        )
        .await
    }

    /// Build it: {"key", "version"}. One move by you, Plan ready to Building, with the version the page showed (a click
    /// that read another version is refused with "This ticket changed: reload"), then the plan's conversation builds.
    async fn build(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "build", request, |shared, registry, conn, request| {
            prw_tickets::StoryStart {
                state_dir: &shared.state_dir,
                reg: registry,
                now: clock::now(),
            }
            .build_it(conn, &Self::key_of(request), &request["version"])
        })
        .await
    }

    /// Send under a question for others: {"key", "id", "text", "link"}.
    async fn question(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "question", request, |shared, _, conn, request| {
            let text = |name: &str| request[name].as_str().unwrap_or("").to_string();
            prw_tickets::Others {
                key: &Self::key_of(request),
            }
            .answer(
                &shared.state_dir,
                conn,
                &text("id"),
                &text("text"),
                &text("link"),
                clock::now(),
            )
        })
        .await
    }

    /// Add a decision: {"key", "text", "link"}.
    async fn decision(app: State<App>, Json(request): Json<Value>) -> Response {
        Self::click(app, "decision", request, |_, _, conn, request| {
            let text = |name: &str| request[name].as_str().unwrap_or("").to_string();
            prw_tickets::Others {
                key: &Self::key_of(request),
            }
            .decision(conn, &text("text"), &text("link"), clock::now())
        })
        .await
    }
}
