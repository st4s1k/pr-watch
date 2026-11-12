//! `POST /api/action {"action": ...}`: the one address of the page's buttons. The request is parsed once into a
//! `Button` (prw-core), and `press` does it by one call on the file that owns it. A word no item has built yet answers
//! 404 with one line. `GET /api/check-steps` is the header's status panel.
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::action::Button;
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
    match Button::parse(&request) {
        Some(button) => press(&app, button, &request).await,
        // the switches are the settings' own words, `<id>-on`, `<id>-off` and `repo-<id>-on|off`
        None => match settingspress::switch(&app, &request).await {
            Some(answer) => answer,
            None => crate::routes::not_yet().await,
        },
    }
}

/// Do one button: each arm is one call on the file that owns it.
async fn press(app: &App, button: Button<'_>, request: &Value) -> Response {
    let watcher = &app.shared.watcher;
    match button {
        Button::Run => loop_answer(app, watcher.check_now().await).await,
        Button::Loop(button) => loop_answer(app, watcher.act(button)).await,
        Button::Quit => {
            let _ = app.shared.quit.send(true);
            Json(json!({"ok": true})).into_response()
        }
        Button::RevealLog(name) => logacts::reveal_log(app, name),
        Button::RevealLogs => logacts::reveal_logs(app),
        Button::SupportBundle => logacts::support_bundle(app),
        Button::RebaseNow => rebasepress::run(app, request),
        Button::ConflictSolve(pr) => rebasepress::solve(app, &pr),
        Button::CheckRerun => mergepress::rerun(app, request),
        Button::TakeWatcher => retired("the check loop runs in this prw: nothing to move"),
        Button::PauseNoteSeen => retired("no pause from before to see"),
        Button::EndRogue(id) => sessions::end_rogue(app, id).await,
        Button::Fix(button) => fixpress::button(app, button, request),
        Button::Review(button) => reviewpress::button(app, button, request).await,
        Button::Settings(button) => settingspress::button(app, button, request).await,
    }
}

/// A word of the page that belonged to the LaunchAgent's watcher, which prw serve replaces: `said` is why nothing is
/// left to do. The page's part for it goes with its next edit.
fn retired(said: &str) -> Response {
    Json(json!({"ok": true, "message": said})).into_response()
}

async fn steps(State(app): State<App>) -> Json<Value> {
    Json(prw_loop::check_steps(&app.shared.state_dir))
}
