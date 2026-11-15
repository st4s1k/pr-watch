//! Rebase now and Solve on the page: `POST /api/action {"action": "rebase-now", "prs": [...], "ask": true}` and
//! `{"action": "conflict-solve", "repo", "pr"}`. They answer `{"ok", "message", ...}`; 400 when it did not do it (the
//! page's way).
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::app::App;

/// The Rebase now and Solve presses.
pub struct RebasePress;

impl RebasePress {
    /// Run one press with the state's context.
    fn pressed(app: &App, press: impl FnOnce(&mut Ctx) -> (bool, Value)) -> Response {
        let shared = &app.shared;
        let (ok, body) = shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            press(&mut ctx)
        });
        let code = if ok {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        };
        (code, Json(body)).into_response()
    }

    /// Rebase now on the PRs of `keys`; with `ask`, only what it would do.
    pub fn run(app: &App, keys: &[&str], ask: bool) -> Response {
        Self::pressed(app, |ctx| {
            prw_rebase::now::Pressed::press(ctx, &app.shared.state_dir, keys, ask)
        })
    }

    /// Solve on a conflict's row.
    pub fn solve(app: &App, pr: &PrKey) -> Response {
        Self::pressed(app, |ctx| {
            let (ok, message) =
                prw_rebase::conflict::ConflictJob::press(ctx, &app.shared.state_dir, pr);
            (ok, json!({"ok": ok, "message": message}))
        })
    }
}
