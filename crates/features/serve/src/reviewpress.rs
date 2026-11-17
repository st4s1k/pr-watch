//! The review queue's presses on the page (`POST /api/action`): Review now, Stop, Close, Pause, Resume, the busy
//! question's answer, your own order, how many passes run at once, and Move to Quiet and Back to Your turn. They answer `{"ok", "message"}` and what else
//! the page reads (`busy`, `ask`); 400 when the press did not do it, but for the question a raise asks. Every answer carries the state in `status`, a refused one too.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::action::{Button, ReviewButton};
use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_pr::engine::Ctx;
use prw_reviews::{Press, Said};
use serde_json::{json, Value};

use crate::app::App;

/// The presses of the review queue.
pub struct ReviewPress;

impl ReviewPress {
    /// A button of the review queue (`POST /api/action`): its owner's press, run.
    pub async fn button(app: &App, request: &Value) -> Response {
        let (held, request) = (app.clone(), request.clone());
        let said = tokio::task::spawn_blocking(move || Self::pressed_by(&held, &request))
            .await
            .unwrap_or_else(|_| Self::broken("the press broke"));
        Self::answer(app, said).await
    }

    fn broken(message: &str) -> Said {
        Said {
            ok: false,
            message: message.into(),
            extra: json!({}),
        }
    }

    /// The button of `request`, pressed on the calling thread.
    fn pressed_by(app: &App, request: &Value) -> Said {
        let Some(Button::Review(button)) = Button::parse(request) else {
            return Self::broken("not a press of the review queue");
        };
        Self::pressed(app, |ctx, dir| match button {
            ReviewButton::Now(pr) => Press::now(ctx, dir, &pr),
            ReviewButton::QuietMove(pr) => Press::quiet(ctx, dir, &pr, false),
            ReviewButton::QuietBack(pr) => Press::quiet(ctx, dir, &pr, true),
            ReviewButton::MarkFinding { pr, id, mark, why } => {
                prw_reviews::Found::mark(ctx, dir, &pr, id, mark, why)
            }
            ReviewButton::Stop(pr) => Press::stop(ctx, dir, &pr),
            ReviewButton::Close(pr) => Press::close(ctx, dir, &pr),
            ReviewButton::Pause(pr) => Press::pause(ctx, dir, &pr),
            ReviewButton::Resume(pr) => Press::resume(ctx, dir, &pr),
            ReviewButton::Busy { pr, how, always } => Press::busy(ctx, dir, &pr, how, always),
            ReviewButton::Order { keys, reset, moved } => {
                Press::order(ctx, dir, &keys, reset, moved)
            }
            ReviewButton::AtOnce { queue, n, ack } => Press::at_once(ctx, dir, queue, n, ack),
        })
    }

    /// Run one press of the review queue with the state's context.
    fn pressed(app: &App, press: impl FnOnce(&mut Ctx, &StateDir) -> Said) -> Said {
        let shared = &app.shared;
        shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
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
        crate::cards::CardRoutes::put_state(app, &mut body).await;
        (code, Json(body)).into_response()
    }
}
