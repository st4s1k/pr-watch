//! Rebase now and Solve on the page: `POST /api/action {"action": "rebase-now", "prs": [...], "ask": true}` and
//! `{"action": "conflict-solve", "repo", "pr"}`. They answer `{"ok", "message", ...}`; 400 when it did not do it (the
//! page's way).
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::prkey::PrKey;
use prw_core::{clock, settings};
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::app::App;

/// Run one press with the state's context.
fn pressed(app: &App, press: impl FnOnce(&mut Ctx) -> (bool, Value)) -> Response {
    let shared = &app.shared;
    let (ok, body) = shared.with_db(|conn| {
        let mut ctx = Ctx {
            conn,
            reg: &shared.registry,
            now: clock::now(),
            auto_push: settings::auto_push(&shared.state_dir),
            auto_fix: settings::auto_fix(&shared.state_dir),
            auto_merge: settings::auto_merge(&shared.state_dir),
        };
        press(&mut ctx)
    });
    let code = if ok {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    (code, Json(body)).into_response()
}

pub fn run(app: &App, request: &Value) -> Response {
    pressed(app, |ctx| {
        prw_rebase::now::press(ctx, &app.shared.state_dir, request)
    })
}

/// Solve on a conflict's row.
pub fn solve(app: &App, request: &Value) -> Response {
    let repo = request["repo"].as_str().unwrap_or_default();
    let number = request["pr"].as_u64().unwrap_or_default();
    pressed(app, |ctx| {
        let (ok, message) =
            prw_rebase::conflict::press(ctx, &app.shared.state_dir, &PrKey::new(repo, number));
        (ok, json!({"ok": ok, "message": message}))
    })
}
