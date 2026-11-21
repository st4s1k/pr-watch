//! The fix session's presses on the page: a card's Send, Auto-fix and Auto-push switches and Tell (`POST /api/action`), and a
//! teammate's comment Mark and Post. They answer `{"ok", "message"}`; 409 when the press did not do it.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::action::FixButton;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_fix::press::{Press, Said};
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::app::App;

/// The fix session's presses.
pub struct FixPress;

impl FixPress {
    pub fn routes() -> Router<App> {
        Router::new()
            .route(
                "/api/teamcomments/post",
                post(
                    |State(app): State<App>, Json(request): Json<Value>| async move {
                        let (pr, id) = (PrKey::pressed(&request), Self::text(&request, "id"));
                        Self::run(&app, |ctx, dir| Press::post(ctx, dir, &pr, id))
                    },
                ),
            )
            .route(
                "/api/teamcomments/mark",
                post(
                    |State(app): State<App>, Json(request): Json<Value>| async move {
                        let (pr, id) = (PrKey::pressed(&request), Self::text(&request, "id"));
                        Self::run(&app, |ctx, dir| {
                            Press::mark(ctx, dir, &pr, id, Self::text(&request, "mark"))
                        })
                    },
                ),
            )
    }

    /// A field of a teammate's comment's request as text; "" when it is left out.
    fn text<'a>(request: &'a Value, field: &str) -> &'a str {
        request[field].as_str().unwrap_or_default()
    }

    /// A button of the fix session's card (`POST /api/action`): its owner's press, run.
    pub fn button(app: &App, button: FixButton) -> Response {
        Self::run(app, |ctx, dir| match button {
            FixButton::Send { pr, ids } => Press::send(ctx, dir, &pr, &ids),
            FixButton::AutoFix { pr, on } => Press::switch(ctx, dir, &pr, on),
            FixButton::AutoPush { pr, on } => Press::push_switch(ctx, dir, &pr, on),
            FixButton::Tell { pr, how } => Press::tell_row(ctx, dir, &pr, how),
            FixButton::Push(pr) => Press::push(ctx, dir, &pr),
            FixButton::MarkReady(pr) => Press::mark_ready(ctx, dir, &pr),
        })
    }

    /// Run one press of the fix crate with the state's context.
    fn run(app: &App, press: impl FnOnce(&mut Ctx, &StateDir) -> Said) -> Response {
        let shared = &app.shared;
        let (ok, message) = shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            press(&mut ctx, &shared.state_dir)
        });
        let code = if ok {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        (code, Json(json!({"ok": ok, "message": message}))).into_response()
    }
}
