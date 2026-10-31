//! The Sessions sheet's addresses: every session prw started, live or ended, and any host no record knows, with
//! End it for a host nothing owns. The sessions' state is read from pr-watch.db, which the hooks write.
use std::collections::HashMap;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use prw_core::session::client;
use prw_sessions::{end, page, record, view};
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::app::{App, Shared};

/// How often the sessions are looked over: hosts gone, sessions idle too long.
const TICK: Duration = Duration::from_secs(30);

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/sessions", get(list))
        .route("/api/runs", get(runs))
}

fn failed(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({"ok": false, "message": message}))).into_response()
}

/// `GET /api/sessions?page=`: one page of the Sessions sheet, as the page draws it.
async fn list(State(app): State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
    let page = ask
        .get("page")
        .and_then(|page| page.parse().ok())
        .unwrap_or(1);
    let read = app
        .shared
        .reader()
        .and_then(|conn| page::sheet(&app.shared.state_dir, &conn, page));
    match read {
        Ok(sheet) => Json(sheet).into_response(),
        Err(why) => failed(StatusCode::INTERNAL_SERVER_ERROR, &why),
    }
}

/// `GET /api/runs?repo=&pr=`: the sessions of one PR, or all of them.
async fn runs(State(app): State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
    let pr = match (ask.get("repo"), ask.get("pr")) {
        (Some(repo), Some(pr)) => format!("{repo}#{pr}"),
        _ => String::new(),
    };
    let read = app.shared.reader().and_then(|conn| record::all(&conn));
    match read {
        Ok(all) => {
            let runs: Vec<Value> = all
                .iter()
                .filter(|one| pr.is_empty() || one.pr == pr)
                .map(view::of)
                .collect();
            Json(json!({"runs": runs})).into_response()
        }
        Err(why) => failed(StatusCode::INTERNAL_SERVER_ERROR, &why),
    }
}

/// `POST /api/action {"action": "end-rogue", "tmux"}` (the page's End it names the row's window; `id` is the same):
/// ends a host no live record knows. A host with a live record is never called rogue.
pub async fn end_rogue(app: &App, request: &Value) -> Response {
    let id = request["tmux"]
        .as_str()
        .or(request["id"].as_str())
        .unwrap_or_default();
    let sheet = app
        .shared
        .reader()
        .and_then(|conn| view::sheet(&app.shared.state_dir, &conn));
    let Ok(sheet) = sheet else {
        return failed(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the sessions cannot be read",
        );
    };
    match sheet
        .iter()
        .find(|one| one["id"] == id && one["live"] == true)
    {
        None => failed(StatusCode::NOT_FOUND, "No such session is running."),
        Some(one) if one["rogue"] != true => failed(
            StatusCode::CONFLICT,
            "A session of PR Watch is not ended here.",
        ),
        Some(_) => match client::end(&app.shared.state_dir, id) {
            Ok(()) => Json(json!({"ok": true})).into_response(),
            Err(why) => failed(StatusCode::INTERNAL_SERVER_ERROR, &why),
        },
    }
}

/// Looks the sessions over every `TICK` until Quit: a record whose host is gone ends, an idle one is closed.
pub async fn tick(shared: std::sync::Arc<Shared>, mut stop: watch::Receiver<bool>) {
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tokio::time::sleep(TICK) => {}
        }
        let looking = shared.clone();
        let _ = tokio::task::spawn_blocking(move || {
            looking.with_db(|db| end::reap(db, &looking.state_dir))
        })
        .await;
    }
}
