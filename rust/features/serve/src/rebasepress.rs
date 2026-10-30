//! Rebase now on the page: `POST /api/action {"action": "rebase-now", "prs": [...], "ask": true}`. It answers
//! `{"ok", "message", ...}`; 400 when it did not do it (the page's way).
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::{clock, settings};
use prw_pr::engine::Ctx;
use serde_json::Value;

use crate::app::App;

pub fn run(app: &App, request: &Value) -> Response {
    let shared = &app.shared;
    let (ok, body) = shared.with_db(|conn| {
        let mut ctx = Ctx {
            conn,
            reg: &shared.registry,
            now: clock::now(),
            auto_push: settings::auto_push(&shared.state_dir),
            auto_merge: settings::auto_merge(&shared.state_dir),
        };
        prw_rebase::now::press(&mut ctx, &shared.state_dir, request)
    });
    let code = if ok {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    (code, Json(body)).into_response()
}
