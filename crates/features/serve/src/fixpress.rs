//! The fix session's presses on the page: a card's Send, Auto-fix and Auto-push switches and Tell (`POST /api/action`), and a
//! teammate's comment Mark and Post. They answer `{"ok", "message"}`; 409 when the press did not do it.
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::{clock, settings};
use prw_fix::press::{self, Said};
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::app::App;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/api/teamcomments/post",
            post(
                |State(app): State<App>, Json(request): Json<Value>| async move {
                    run(&app, press::post, &request)
                },
            ),
        )
        .route(
            "/api/teamcomments/mark",
            post(
                |State(app): State<App>, Json(request): Json<Value>| async move {
                    run(&app, press::mark, &request)
                },
            ),
        )
}

/// The words of `POST /api/action` this file answers.
pub fn answers(word: &str) -> Option<fn(&mut Ctx, &std::path::Path, &Value) -> Said> {
    match word {
        "thread-send" => Some(press::send),
        "thread-autofix" => Some(press::switch),
        "thread-autopush" => Some(press::push_switch),
        "thread-tell" => Some(press::tell_row),
        _ => None,
    }
}

pub fn run(
    app: &App,
    press: fn(&mut Ctx, &std::path::Path, &Value) -> Said,
    request: &Value,
) -> Response {
    let shared = &app.shared;
    let (ok, message) = shared.with_db(|conn| {
        let mut ctx = Ctx {
            conn,
            reg: &shared.registry,
            now: clock::now(),
            auto_push: settings::auto_push(&shared.state_dir),
            auto_fix: settings::auto_fix(&shared.state_dir),
            auto_merge: settings::auto_merge(&shared.state_dir),
        };
        press(&mut ctx, &shared.state_dir, request)
    });
    let code = if ok {
        StatusCode::OK
    } else {
        StatusCode::CONFLICT
    };
    (code, Json(json!({"ok": ok, "message": message}))).into_response()
}
