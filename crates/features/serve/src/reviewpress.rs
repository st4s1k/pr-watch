//! The review queue's presses on the page (`POST /api/action`): Review now, Stop, Close, Pause, Resume, the busy
//! question's answer, your own order, how many passes run at once, and Move to Quiet and Back to Your turn. They answer `{"ok", "message"}` and what else
//! the page reads (`busy`, `ask`); 400 when the press did not do it, but for the question a raise asks. Every answer carries the state in `status`, a refused one too.
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::{clock, settings};
use prw_pr::engine::Ctx;
use prw_reviews::press::{self, Said};
use serde_json::{json, Value};

use crate::app::App;

type Press = fn(&mut Ctx, &std::path::Path, &Value) -> Said;

/// The words of `POST /api/action` this file answers.
pub fn answers(word: &str) -> Option<Press> {
    match word {
        "review-now" | "review-mine" => Some(press::now),
        "quiet-move" | "quiet-back" => Some(Said::quiet),
        "mark-finding" => Some(prw_reviews::mark::finding),
        "review-stop" => Some(press::stop),
        "review-close" => Some(press::close),
        "review-pause" => Some(press::pause),
        "review-resume" => Some(press::resume),
        "review-busy" => Some(press::busy),
        "queue-order" => Some(press::order),
        "at-once" => Some(press::at_once),
        _ => None,
    }
}

pub async fn run(app: &App, press: Press, request: &Value) -> Response {
    let shared = &app.shared;
    let said = shared.with_db(|conn| {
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
    let asks = said.extra["ask"].is_object();
    let code = if said.ok || asks {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    let mut body = json!({"ok": said.ok, "message": said.message});
    for (name, value) in said.extra.as_object().into_iter().flatten() {
        body[name] = value.clone();
    }
    crate::cards::put_state(app, &mut body).await;
    (code, Json(body)).into_response()
}
