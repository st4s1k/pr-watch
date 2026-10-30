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
use serde_json::{json, Value};

use crate::app::{App, Shared};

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
}

/// Run `job` on a thread that may block, and answer with its (status, body).
async fn work(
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
        shared.with_db(|conn| prw_tickets::opened(&shared.state_dir, conn, clock::now()));
    }
    match shared.reader() {
        Ok(conn) => prw_tickets::answer(&shared.state_dir, &conn),
        Err(why) => json!({"ok": false, "message": why}),
    }
}

fn moves(shared: &Shared, fresh: bool) -> Value {
    shared.with_db(|conn| prw_tickets::jira_moves(&shared.state_dir, conn, fresh))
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
        Err(why) => (500, json!({"ok": false, "message": why})),
    })
    .await
}

async fn comments(app: State<App>, Query(ask): Ask) -> Response {
    let key = ask.get("key").cloned().unwrap_or_default();
    work(app, move |shared| match shared.reader() {
        Ok(conn) => prw_tickets::comments(&shared.state_dir, &conn, &key),
        Err(why) => (500, json!({"ok": false, "message": why})),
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

/// Build it: {"key", "version"}. One move by you, Plan ready to Building, with the version the page showed; a click that
/// read another version is refused with "This ticket changed: reload".
async fn build(app: State<App>, Json(request): Json<Value>) -> Response {
    let registry = app.shared.registry.clone();
    work(app, move |shared| {
        let key = request["key"].as_str().unwrap_or("").to_string();
        let (ok, message) = shared.with_db(|conn| {
            prw_tickets::press(
                &registry,
                conn,
                (&key, "build_it"),
                &request["version"],
                clock::now(),
            )
        });
        let mut said = json!({"ok": ok, "answer": tab(shared, false)});
        if !message.is_empty() {
            said["message"] = json!(message);
        }
        (if ok { 200 } else { 409 }, said)
    })
    .await
}
