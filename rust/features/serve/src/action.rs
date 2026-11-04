//! `POST /api/action {"action": ...}`: the one address of the page's buttons. Each word has its row in `ACTIONS`; a
//! word no item has built yet answers 404 with one line. `GET /api/check-steps` is the header's status panel.
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::app::App;
use crate::{fixpress, logacts, mergepress, rebasepress, reviewpress, sessions, settingspress};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/action", post(action))
        .route("/api/check-steps", get(steps))
}

/// An answer of the check loop, with the whole state: 409 when it says it did not do it (the page's way).
async fn loop_answer(app: &App, mut answer: Value) -> Response {
    let code = if answer["ok"] == true {
        StatusCode::OK
    } else {
        StatusCode::CONFLICT
    };
    crate::cards::put_state(app, &mut answer).await;
    (code, Json(answer)).into_response()
}

async fn action(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let watcher = &app.shared.watcher;
    match request["action"].as_str().unwrap_or_default() {
        "run" => loop_answer(&app, watcher.check_now().await).await,
        word @ ("status" | "shutdown" | "power-on" | "reopen") => {
            loop_answer(&app, watcher.act(word)).await
        }
        "quit" => {
            let _ = app.shared.quit.send(true);
            Json(json!({"ok": true})).into_response()
        }
        "reveal-log" => logacts::reveal_log(&app, &request),
        "reveal-logs" => logacts::reveal_logs(&app),
        "support-bundle" => logacts::support_bundle(&app),
        "rebase-now" => rebasepress::run(&app, &request),
        "conflict-solve" => rebasepress::solve(&app, &request),
        "check-rerun" => mergepress::rerun(&app, &request),
        word @ ("take-watcher" | "pause-note-seen") => retired(word),
        "end-rogue" => sessions::end_rogue(&app, &request).await,
        word => match (fixpress::answers(word), reviewpress::answers(word)) {
            (Some(press), _) => fixpress::run(&app, press, &request),
            (None, Some(press)) => reviewpress::run(&app, press, &request).await,
            (None, None) => match settingspress::settings_action(&app, word, &request).await {
                Some(answer) => answer,
                None => crate::routes::not_yet().await,
            },
        },
    }
}

/// Two words of the page that belonged to the LaunchAgent's watcher, which prw serve replaces: no other copy of the
/// watcher runs, and no pause from before waits to be seen. The page's part for them goes with its next edit.
fn retired(word: &str) -> Response {
    let said = if word == "take-watcher" {
        "the check loop runs in this prw: nothing to move"
    } else {
        "no pause from before to see"
    };
    Json(json!({"ok": true, "message": said})).into_response()
}

async fn steps(State(app): State<App>) -> Json<Value> {
    Json(prw_loop::check_steps(&app.shared.state_dir))
}
