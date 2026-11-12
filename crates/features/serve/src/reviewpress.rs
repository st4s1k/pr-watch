//! The review queue's presses on the page (`POST /api/action`): Review now, Stop, Close, Pause, Resume, the busy
//! question's answer, your own order, how many passes run at once, and Move to Quiet and Back to Your turn. They answer `{"ok", "message"}` and what else
//! the page reads (`busy`, `ask`); 400 when the press did not do it, but for the question a raise asks. Every answer carries the state in `status`, a refused one too.
use std::path::Path;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::action::ReviewButton;
use prw_core::{clock, settings};
use prw_pr::engine::Ctx;
use prw_reviews::press::{self, Said};
use serde_json::json;

use crate::app::App;

/// A button of the review queue (`POST /api/action`): its owner's press, run.
pub async fn button(app: &App, button: ReviewButton<'_>) -> Response {
    let said = pressed(app, |ctx, dir| match button {
        ReviewButton::Now(pr) => press::now(ctx, dir, &pr),
        ReviewButton::QuietMove(pr) => Said::quiet(ctx, dir, &pr, false),
        ReviewButton::QuietBack(pr) => Said::quiet(ctx, dir, &pr, true),
        ReviewButton::MarkFinding { pr, id, mark, why } => {
            prw_reviews::mark::finding(ctx, dir, &pr, id, mark, why)
        }
        ReviewButton::Stop(pr) => press::stop(ctx, dir, &pr),
        ReviewButton::Close(pr) => press::close(ctx, dir, &pr),
        ReviewButton::Pause(pr) => press::pause(ctx, dir, &pr),
        ReviewButton::Resume(pr) => press::resume(ctx, dir, &pr),
        ReviewButton::Busy { pr, how, always } => press::busy(ctx, dir, &pr, how, always),
        ReviewButton::Order { keys, reset, moved } => press::order(ctx, dir, &keys, reset, moved),
        ReviewButton::AtOnce { queue, n, ack } => press::at_once(ctx, dir, queue, n, ack),
    });
    answer(app, said).await
}

/// Run one press of the review queue with the state's context.
fn pressed(app: &App, press: impl FnOnce(&mut Ctx, &Path) -> Said) -> Said {
    let shared = &app.shared;
    shared.with_db(|conn| {
        let mut ctx = Ctx {
            conn,
            reg: &shared.registry,
            now: clock::now(),
            auto_push: settings::auto_push(&shared.state_dir),
            auto_fix: settings::auto_fix(&shared.state_dir),
            auto_merge: settings::auto_merge(&shared.state_dir),
        };
        press(&mut ctx, &shared.state_dir)
    })
}

/// What a press answers, with the whole state.
async fn answer(app: &App, said: Said) -> Response {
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
