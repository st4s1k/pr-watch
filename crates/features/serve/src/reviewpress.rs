//! The review queue's presses on the page (`POST /api/action`): Review now, Stop, Close, Pause, Resume, the busy
//! question's answer, your own order, how many passes run at once, and Move to Quiet and Back to Your turn. They answer `{"ok", "message"}` and what else
//! the page reads (`busy`, `ask`); 400 when the press did not do it, but for the question a raise asks. Every answer carries the state in `status`, a refused one too.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::action::Button;
use serde_json::{json, Value};

use crate::app::App;
use crate::cardbuttons::CardButtons;

/// The presses of the review queue.
pub struct ReviewPress;

impl ReviewPress {
    pub async fn button(app: &App, request: &Value) -> Response {
        let (held, request) = (app.clone(), request.clone());
        let (ok, body) = tokio::task::spawn_blocking(move || Self::pressed_by(&held, &request))
            .await
            .unwrap_or_else(|_| Self::broken("the press broke"));
        Self::answer(app, ok, body).await
    }

    fn broken(message: &str) -> (bool, Value) {
        (false, json!({"ok": false, "message": message}))
    }

    fn pressed_by(app: &App, request: &Value) -> (bool, Value) {
        match Button::parse(request) {
            Some(button @ Button::Review(_)) => CardButtons::held(app, button)
                .unwrap_or_else(|| Self::broken("not a press of the review queue")),
            _ => Self::broken("not a press of the review queue"),
        }
    }

    async fn answer(app: &App, ok: bool, mut body: Value) -> Response {
        let asks = body["ask"].is_object();
        let code = if ok || asks {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        };
        crate::cards::CardRoutes::put_state(app, &mut body).await;
        (code, Json(body)).into_response()
    }
}
