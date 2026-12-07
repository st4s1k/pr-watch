use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::config::Settings;
use prw_fix::press::{Press, Said};
use prw_pr::engine::Ctx;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::app::App;
use crate::parts::ServeParts;

pub struct FixPress;

impl FixPress {
    pub fn routes() -> Router<App> {
        Router::new()
            .route(
                "/api/teamcomments/post",
                post(
                    |State(app): State<App>, Json(request): Json<Value>| async move {
                        let (pr, id) = (PrKey::pressed(&request), Self::text(&request, "id"));
                        Self::run(&app, |ctx, dir, parts| {
                            let board = parts.board();
                            let fixes = parts.fixes(dir, board.signed_in().then_some(board));
                            Press::post(ctx, dir, fixes, &pr, id)
                        })
                    },
                ),
            )
            .route(
                "/api/teamcomments/mark",
                post(
                    |State(app): State<App>, Json(request): Json<Value>| async move {
                        let (pr, id) = (PrKey::pressed(&request), Self::text(&request, "id"));
                        Self::run(&app, |ctx, dir, _| {
                            Press::mark(ctx, dir, &pr, id, Self::text(&request, "mark"))
                        })
                    },
                ),
            )
    }

    fn text<'a>(request: &'a Value, field: &str) -> &'a str {
        request[field].as_str().unwrap_or_default()
    }

    fn run(
        app: &App,
        press: impl FnOnce(&mut Ctx, &StateDir, &dyn ServeParts) -> Said,
    ) -> Response {
        let shared = &app.shared;
        let (ok, message) = shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            press(&mut ctx, &shared.state_dir, &*shared.parts)
        });
        let code = if ok {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        (code, Json(json!({"ok": ok, "message": message}))).into_response()
    }
}
