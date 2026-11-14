//! My tickets' addresses: the tab's answer, its groups and comments, and Settings › Tickets › Jira moves. They read the
//! kept read of Jira; only the tab opening (`/read`), the comments and a Move reach Jira, on a thread of their own (the
//! Jira client blocks).
use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::clock;
use prw_core::power::Power;
use serde_json::{json, Value};

use crate::app::{App, Shared};

use prw_tickets::ticket::Ticket;

type Ask = Query<HashMap<String, String>>;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/api/tickets",
            get(|app: State<App>| work(app, |s| (200, tab(s, false)))),
        )
        .route(
            "/api/tickets/read",
            post(|app: State<App>| work(app, |s| (200, tab(s, true)))),
        )
        .route("/api/tickets/groups", get(groups))
        .route("/api/tickets/comments", get(comments))
        .route(
            "/api/tickets/jiramoves",
            get(|app: State<App>| work(app, |s| (200, moves(s, false)))),
        )
        .route(
            "/api/tickets/jiramoves/read",
            post(|app: State<App>| work(app, |s| (200, moves(s, true)))),
        )
        .route("/api/tickets/jiramove", post(jiramove))
        .route("/api/tickets/build", post(build))
        .route("/api/tickets/start", post(start))
        .route("/api/tickets/mine", post(mine))
        .route("/api/tickets/stop", post(stop))
        .route("/api/tickets/unclaim", post(unclaim))
        .route("/api/tickets/resume", post(resume))
        .route("/api/tickets/answer", post(answer))
        .route("/api/tickets/mark", post(mark))
        .route("/api/tickets/auto", post(auto))
        .route("/api/tickets/choose", post(choose))
        .route("/api/tickets/question", post(question))
        .route("/api/tickets/decision", post(decision))
}

/// Run `job` on a thread that may block, and answer with its (status, body).
pub(crate) async fn work(
    State(app): State<App>,
    job: impl FnOnce(&Shared) -> (u16, Value) + Send + 'static,
) -> Response {
    let shared: Arc<Shared> = app.shared.clone();
    let (code, body) = tokio::task::spawn_blocking(move || job(&shared))
        .await
        .unwrap_or_else(|_| (500, json!({"ok": false, "message": "the read broke"})));
    (
        StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
        Json(body),
    )
        .into_response()
}

/// The tab's answer; with `fresh`, Jira read first when its read is older than one minute.
fn tab(shared: &Shared, fresh: bool) -> Value {
    if fresh {
        shared.with_db(|conn| {
            prw_tickets::Check {
                state_dir: &shared.state_dir,
                now: clock::now(),
            }
            .opened(conn)
        });
    }
    match shared.reader() {
        Ok(conn) => {
            let mut answer = prw_tickets::answer(&shared.state_dir, &conn);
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
    work(app, move |shared| match shared.reader() {
        Ok(conn) => {
            let asked: Vec<&str> = keys
                .split(',')
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .collect();
            (
                200,
                prw_tickets::groups_of(&shared.state_dir, &conn, &asked),
            )
        }
        Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
    })
    .await
}

async fn comments(app: State<App>, Query(ask): Ask) -> Response {
    let key = ask.get("key").cloned().unwrap_or_default();
    work(app, move |shared| match shared.reader() {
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
    work(app, move |shared| {
        let text = |name: &str| request[name].as_str().unwrap_or("").to_string();
        let (ok, message) = shared.with_db(|conn| {
            prw_tickets::move_answer(
                &shared.state_dir,
                conn,
                &text("key"),
                &text("point"),
                request["yes"] == true,
            )
        });
        let mut said = json!({"ok": ok, "answer": tab(shared, false)});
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
    work(app, move |shared| {
        let outcome = shared.with_db(|conn| act(shared, &registry, conn, &request));
        let mut said = json!({"ok": outcome.is_ok(), "answer": tab(shared, false)});
        let line = outcome
            .as_ref()
            .map_or_else(ToString::to_string, Clone::clone);
        if outcome.is_err() {
            let key = key_of(&request);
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
    click(app, "start", request, |shared, registry, conn, request| {
        let key = key_of(request);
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
    click(app, "mine", request, |shared, registry, conn, request| {
        prw_tickets::MySession {
            state_dir: &shared.state_dir,
        }
        .start(registry, conn, &key_of(request), clock::now())
    })
    .await
}

/// The card's Fully automatic switch: {"key", "on"}.
async fn auto(app: State<App>, Json(request): Json<Value>) -> Response {
    click(app, "auto", request, |_, _, conn, request| {
        prw_tickets::AutoFix::flip(conn, &key_of(request), request["on"] == true)
    })
    .await
}

/// A choice of the dialog open in the session's window: {"key", "id", "question", "choice"}.
async fn choose(app: State<App>, Json(request): Json<Value>) -> Response {
    click(app, "choose", request, |shared, _, conn, request| {
        prw_tickets::choose_in_window(&shared.state_dir, conn, &key_of(request), request)
    })
    .await
}

/// Stop: {"key", "version"}: its sessions end; its branch, folder and plan stay.
async fn stop(app: State<App>, Json(request): Json<Value>) -> Response {
    click(app, "stop", request, |shared, registry, conn, request| {
        prw_tickets::StoryStart {
            state_dir: &shared.state_dir,
            reg: registry,
            now: clock::now(),
        }
        .stop(conn, &key_of(request), &request["version"])
    })
    .await
}

/// Give back: {"key"}: your claim goes. With a PR of yours the ticket goes to PR open; with none it is planned again.
async fn unclaim(app: State<App>, Json(request): Json<Value>) -> Response {
    click(
        app,
        "unclaim",
        request,
        |shared, registry, conn, request| {
            prw_tickets::unclaim(
                &shared.state_dir,
                registry,
                conn,
                &key_of(request),
                clock::now(),
            )
        },
    )
    .await
}

/// Resume: {"key", "version"}: a stopped ticket's conversation goes on with its memory.
async fn resume(app: State<App>, Json(request): Json<Value>) -> Response {
    click(app, "resume", request, |shared, registry, conn, request| {
        Ticket::of(conn, &key_of(request)).resume(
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
    click(app, "answer", request, |shared, registry, conn, request| {
        let text = request["text"].as_str().unwrap_or("");
        prw_tickets::Answer {
            key: &key_of(request),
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
    click(app, "mark", request, |shared, registry, conn, request| {
        let marks = request["marks"].as_array().map_or(&[][..], Vec::as_slice);
        prw_tickets::press_round(
            &shared.state_dir,
            registry,
            conn,
            (&key_of(request), marks),
            clock::now(),
        )
    })
    .await
}

/// Build it: {"key", "version"}. One move by you, Plan ready to Building, with the version the page showed (a click
/// that read another version is refused with "This ticket changed: reload"), then the plan's conversation builds.
async fn build(app: State<App>, Json(request): Json<Value>) -> Response {
    click(app, "build", request, |shared, registry, conn, request| {
        prw_tickets::StoryStart {
            state_dir: &shared.state_dir,
            reg: registry,
            now: clock::now(),
        }
        .build_it(conn, &key_of(request), &request["version"])
    })
    .await
}

/// Send under a question for others: {"key", "id", "text", "link"}.
async fn question(app: State<App>, Json(request): Json<Value>) -> Response {
    click(app, "question", request, |shared, _, conn, request| {
        let text = |name: &str| request[name].as_str().unwrap_or("").to_string();
        prw_tickets::Others {
            key: &key_of(request),
        }
        .answer(
            &shared.state_dir,
            conn,
            &text("id"),
            (&text("text"), &text("link")),
            clock::now(),
        )
    })
    .await
}

/// Add a decision: {"key", "text", "link"}.
async fn decision(app: State<App>, Json(request): Json<Value>) -> Response {
    click(app, "decision", request, |_, _, conn, request| {
        let text = |name: &str| request[name].as_str().unwrap_or("").to_string();
        prw_tickets::Others {
            key: &key_of(request),
        }
        .decision(conn, (&text("text"), &text("link")), clock::now())
    })
    .await
}
