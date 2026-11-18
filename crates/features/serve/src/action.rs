//! `POST /api/action {"action": ...}`: the one address of the page's buttons. The request is parsed once into a
//! `Button` (prw-core) with its PR and its own fields, and `press` does it by one call on the file that owns it. A word
//! no item has built yet answers 404 with one line. `GET /api/check-steps` is the header's status panel.
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::action::Button;
use prw_core::clock;
use prw_core::log;
use prw_core::prkey::PrKey;
use serde_json::{json, Value};

use crate::app::App;
use crate::fixpress::FixPress;
use crate::logacts::LogActs;
use crate::mergepress::MergePress;
use crate::rebasepress::RebasePress;
use crate::reviewpress::ReviewPress;
use crate::sessions::SessionRoutes;
use crate::settingspress::SettingsPress;

/// A press that takes this long or longer gets a line in the actions log.
const SLOW: Duration = Duration::from_secs(2);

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
        let begun = clock::begin();
        let answer = Self::dispatch(&app, &request).await;
        Self::slow(
            &request,
            Duration::from_secs_f64(clock::elapsed(begun)),
            answer.status(),
        );
        answer
    }

    /// One line in the actions log for a press that took over `SLOW`: which press, which PR, how long, what status.
    fn slow(request: &Value, took: Duration, status: StatusCode) {
        if took < SLOW {
            return;
        }
        let pr = PrKey::pressed(request);
        let on = if pr.number() == 0 {
            String::new()
        } else {
            format!(" {}#{}", pr.repo(), pr.number())
        };
        let word = request["action"].as_str().unwrap_or_default();
        log::action(&format!(
            "press {word}{on}: {} s, {}",
            took.as_secs(),
            status.as_u16()
        ));
    }

    async fn dispatch(app: &App, request: &Value) -> Response {
        match Button::parse(request) {
            Some(button) => Self::press(app, button, request).await,
            // the switches are the settings' own words, `<id>-on`, `<id>-off` and `repo-<id>-on|off`
            None => match SettingsPress::switch(app, request).await {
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
            Button::RebaseNow { .. }
            | Button::ConflictSolve(_)
            | Button::CheckRerun { .. }
            | Button::CheckAgain(_)
            | Button::MergeAgain(_)
            | Button::Fix(_) => Self::off_thread(app, request).await,
            Button::TakeWatcher => {
                Self::retired("the check loop runs in this prw: nothing to move")
            }
            Button::PauseNoteSeen => Self::retired("no pause from before to see"),
            Button::EndRogue(id) => SessionRoutes::end_rogue(app, id).await,
            Button::Review(_) => ReviewPress::button(app, request).await,
            Button::Settings(button) => SettingsPress::button(app, button, request).await,
        }
    }

    /// The presses that hold the database lock for as long as they work (a `gh` call, a git run): on a thread that may
    /// block, so the server goes on answering while one runs.
    async fn off_thread(app: &App, request: &Value) -> Response {
        let (app, request) = (app.clone(), request.clone());
        tokio::task::spawn_blocking(move || match Button::parse(&request) {
            Some(button) => Self::held(&app, button),
            None => Self::retired("nothing to do"),
        })
        .await
        .unwrap_or_else(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"ok": false, "message": "the press broke"})),
            )
                .into_response()
        })
    }

    /// The buttons of `off_thread`: each arm is one call on the file that owns it.
    fn held(app: &App, button: Button<'_>) -> Response {
        match button {
            Button::RebaseNow { keys, ask } => RebasePress::run(app, &keys, ask),
            Button::ConflictSolve(pr) => RebasePress::solve(app, &pr),
            Button::CheckRerun { pr, check } => MergePress::rerun(app, &pr, check),
            Button::CheckAgain(pr) => MergePress::again(app, &pr),
            Button::MergeAgain(pr) => MergePress::merge_again(app, &pr),
            Button::Fix(button) => FixPress::button(app, button),
            Button::Loop(_)
            | Button::Quit
            | Button::RevealLog(_)
            | Button::RevealLogs
            | Button::SupportBundle
            | Button::TakeWatcher
            | Button::PauseNoteSeen
            | Button::EndRogue(_)
            | Button::Review(_)
            | Button::Settings(_) => Self::retired("not a press that waits"),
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
