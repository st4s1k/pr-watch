//! The review queue's presses on the page (`POST /api/action`): Review now, Stop, Close, Pause, Resume, the busy
//! question's answer, your own order, how many passes run at once, and Move to Quiet and Back to Your turn. They answer `{"ok", "message"}` and what else
//! the page reads (`busy`, `ask`); 400 when the press did not do it, but for the question a raise asks. Every answer carries the state in `status`, a refused one too.
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::action::ReviewButton;
use prw_core::{clock, settings};
use prw_pr::engine::Ctx;
use prw_reviews::press::{self, Said};
use serde_json::{json, Value};

use crate::app::App;

type Press = fn(&mut Ctx, &std::path::Path, &Value) -> Said;

/// A button of the review queue (`POST /api/action`): its owner's press, run.
pub async fn button(app: &App, button: ReviewButton, request: &Value) -> Response {
    let press: Press = match button {
        ReviewButton::Now => press::now,
        ReviewButton::QuietMove => |ctx, dir, request| Said::quiet(ctx, dir, request, false),
        ReviewButton::QuietBack => |ctx, dir, request| Said::quiet(ctx, dir, request, true),
        ReviewButton::MarkFinding => prw_reviews::mark::finding,
        ReviewButton::Stop => press::stop,
        ReviewButton::Close => press::close,
        ReviewButton::Pause => press::pause,
        ReviewButton::Resume => press::resume,
        ReviewButton::Busy => press::busy,
        ReviewButton::Order => press::order,
        ReviewButton::AtOnce => press::at_once,
    };
    run(app, press, request).await
}

async fn run(app: &App, press: Press, request: &Value) -> Response {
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
