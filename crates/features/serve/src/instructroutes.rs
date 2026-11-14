//! Settings › Claude Code's addresses: your instructions (the list, add, edit, remove, and the skill of Start in my session)
//! and a session's draft. A change answers with the list after it, a refused one with its words and a 400.
use prw_core::statedir::StateDir;
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::app::App;
use crate::tickets::work;

type Change = fn(&StateDir, &Value) -> Result<(), prw_tickets::InstructionsError>;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/tickets/instructions", get(list))
        .route(
            "/api/tickets/instructions/add",
            change(prw_tickets::add_instruction),
        )
        .route(
            "/api/tickets/instructions/edit",
            change(prw_tickets::edit_instruction),
        )
        .route(
            "/api/tickets/instructions/remove",
            change(prw_tickets::remove_instruction),
        )
        .route(
            "/api/tickets/instructions/mine",
            change(prw_tickets::choose_mine),
        )
        .route("/api/tickets/draft", get(draft))
}

/// A POST route of one change.
fn change(how: Change) -> axum::routing::MethodRouter<App> {
    post(move |app: State<App>, Json(request): Json<Value>| apply(app, request, how))
}

async fn list(app: State<App>) -> Response {
    work(app, |shared| {
        (200, prw_tickets::instructions(&shared.state_dir))
    })
    .await
}

/// One change: its answer is the list after it with {"ok": true}, or {"ok": false, "message"} and a 400.
async fn apply(app: State<App>, request: Value, change: Change) -> Response {
    work(app, move |shared| {
        let result = change(&shared.state_dir, &request);
        let mut said = prw_tickets::instructions(&shared.state_dir);
        said["ok"] = json!(result.is_ok());
        if let Err(message) = &result {
            said["message"] = json!(message.to_string());
        }
        (if result.is_ok() { 200 } else { 400 }, said)
    })
    .await
}

/// GET /api/tickets/draft?key=&name=.
async fn draft(app: State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
    work(app, move |shared| {
        let text = |name: &str| ask.get(name).cloned().unwrap_or_default();
        prw_tickets::draft(&shared.state_dir, &text("key"), &text("name"))
    })
    .await
}
