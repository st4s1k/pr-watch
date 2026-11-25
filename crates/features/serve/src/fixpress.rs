use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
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
