//! `POST /api/action {"action": ...}`: the one address of the page's buttons. The request is parsed once into a
//! `Button` (prw-core) with its PR and its own fields, and `press` does it by one call on the file that owns it. A word
//! no item has built yet answers 404 with one line. `GET /api/check-steps` is the header's status panel.
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::action::Button;
use serde_json::{json, Value};

use crate::app::App;
use crate::fixpress::FixPress;
use crate::logacts::LogActs;
use crate::mergepress::MergePress;
use crate::rebasepress::RebasePress;
use crate::reviewpress::ReviewPress;
use crate::sessions::SessionRoutes;
use crate::settingspress::SettingsPress;

/// The page's buttons: one address that does what each button names.
pub struct Buttons;

impl Buttons {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/action", post(Self::action))
            .route("/api/check-steps", get(Self::steps))
    }

    /// An answer of the check loop, with the whole state: 409 when it says it did not do it (the page's way).
    async fn loop_answer(app: &App, mut answer: Value) -> Response {
        let code = if answer["ok"] == true {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        crate::cards::CardRoutes::put_state(app, &mut answer).await;
        (code, Json(answer)).into_response()
    }

    async fn action(State(app): State<App>, Json(request): Json<Value>) -> Response {
        match Button::parse(&request) {
            Some(button) => Self::press(&app, button, &request).await,
            // the switches are the settings' own words, `<id>-on`, `<id>-off` and `repo-<id>-on|off`
            None => match SettingsPress::switch(&app, &request).await {
                Some(answer) => answer,
                None => crate::routes::Routes::not_yet().await,
            },
        }
    }

    /// Do one button: each arm is one call on the file that owns it.
    async fn press(app: &App, button: Button<'_>, request: &Value) -> Response {
        let watcher = &app.shared.watcher;
        match button {
            Button::Loop(button) => Self::loop_answer(app, watcher.act(button).await).await,
            Button::Quit => {
                let _ = app.shared.quit.send(true);
                Json(json!({"ok": true})).into_response()
            }
            Button::RevealLog(name) => LogActs::reveal_log(app, name),
            Button::RevealLogs => LogActs::reveal_logs(app),
            Button::SupportBundle => LogActs::support_bundle(app),
            Button::RebaseNow { keys, ask } => RebasePress::run(app, &keys, ask),
            Button::ConflictSolve(pr) => RebasePress::solve(app, &pr),
            Button::CheckRerun { pr, check } => MergePress::rerun(app, &pr, check),
            Button::CheckAgain(pr) => MergePress::again(app, &pr),
            Button::TakeWatcher => {
                Self::retired("the check loop runs in this prw: nothing to move")
            }
            Button::PauseNoteSeen => Self::retired("no pause from before to see"),
            Button::EndRogue(id) => SessionRoutes::end_rogue(app, id).await,
            Button::Fix(button) => FixPress::button(app, button),
            Button::Review(button) => ReviewPress::button(app, button).await,
            Button::Settings(button) => SettingsPress::button(app, button, request).await,
        }
    }

    /// A word of the page that belonged to the LaunchAgent's watcher, which prw serve replaces: `said` is why nothing is
    /// left to do. The page's part for it goes with its next edit.
    fn retired(said: &str) -> Response {
        Json(json!({"ok": true, "message": said})).into_response()
    }

    async fn steps(State(app): State<App>) -> Json<Value> {
        Json(prw_loop::Steps::new(&app.shared.state_dir).shown())
    }
}
