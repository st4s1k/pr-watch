use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_action::action::Button;
use prw_core::log;
use prw_types::clock;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::app::App;
use crate::cardbuttons::CardButtons;
use crate::logacts::LogActs;
use crate::reviewpress::ReviewPress;
use crate::sessions::SessionRoutes;
use crate::settingspress::SettingsPress;

const SLOW: Duration = Duration::from_secs(2);

pub struct Buttons;

impl Buttons {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/action", post(Self::action))
            .route("/api/check-steps", get(|s| async move { Self::steps(s) }))
    }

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

    fn slow(request: &Value, took: Duration, status: StatusCode) {
        if took < SLOW {
            return;
        }
        let pr = PrKey::pressed(request);
        let on = if pr.number().get() == 0 {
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
            None => match SettingsPress::switch(app, request).await {
                Some(answer) => answer,
                None => crate::routes::Routes::not_yet(),
            },
        }
    }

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
            | Button::PrStop(_)
            | Button::PrResume(_)
            | Button::PrReviewers { .. }
            | Button::Fix(_) => Self::off_thread(app, request).await,
            Button::TakeWatcher => {
                Self::retired("the check loop runs in this prw: nothing to move")
            }
            Button::PauseNoteSeen => Self::retired("no pause from before to see"),
            Button::ProviderNoteSeen => Self::provider_note_seen(app),
            Button::EndRogue(id) => SessionRoutes::end_rogue(app, id),
            Button::SessionEnd(id) => SessionRoutes::end_session(app, id),
            Button::Review(_) => ReviewPress::button(app, request).await,
            Button::Settings(button) => SettingsPress::button(app, button, request).await,
        }
    }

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

    fn held(app: &App, button: Button<'_>) -> Response {
        let fix = matches!(button, Button::Fix(_));
        match CardButtons::held(app, button) {
            Some((true, body)) => Json(body).into_response(),
            Some((false, body)) => {
                let code = if fix {
                    StatusCode::CONFLICT
                } else {
                    StatusCode::BAD_REQUEST
                };
                (code, Json(body)).into_response()
            }
            None => Self::retired("not a press that waits"),
        }
    }

    fn retired(said: &str) -> Response {
        Json(json!({"ok": true, "message": said})).into_response()
    }

    fn provider_note_seen(app: &App) -> Response {
        let note = json!({"seen": ["claude", "agy"], "dismissed": true}).to_string();
        let _ = app
            .shared
            .with_db(|conn| prw_store::keep::Keep::on(conn).serve_put("providers_seen", &note));
        Json(json!({"ok": true})).into_response()
    }

    fn steps(State(app): State<App>) -> Json<Value> {
        Json(prw_loop::Steps::new(&app.shared.state_dir).shown())
    }
}
