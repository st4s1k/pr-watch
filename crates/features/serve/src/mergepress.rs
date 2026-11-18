//! What a PR needs to merge, on the page: the wait marks (`POST /api/waits/set`, `/clear`, `/after/clear`), the merged
//! lines (`POST /api/merged/remove`, `/branch`, `/clear`, `/branches`) and a failing check's Re-run (`POST /api/action
//! check-rerun`, Try the fix again: `check-again`, Try the merge again: `merge-again`). Each answers `{"ok", "message"}`; the code is the press's own (400 a wrong request, 404 not a merged
//! PR, 409 GitHub would close a PR, 502 GitHub said no).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_merge::branch::Branch;
use prw_merge::checks::{CheckSession, Checks};
use prw_merge::merge::Merge;
use prw_merge::waits::Waits;
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::app::App;

type Press = fn(&mut Ctx, &StateDir, &Value) -> (u16, Value);

/// The presses: an address and the function that answers it.
const PRESSES: [(&str, Press); 8] = [
    ("/api/approve", |ctx, dir, request| {
        prw_reviews::Approve::press(ctx, dir, request)
    }),
    ("/api/waits/set", |ctx, _, request| {
        Waits::press_set(ctx, request)
    }),
    ("/api/waits/clear", |ctx, _, request| {
        Waits::press_clear(ctx, request)
    }),
    ("/api/waits/after/clear", |ctx, _, request| {
        Waits::press_after_clear(ctx, request)
    }),
    ("/api/merged/remove", |ctx, _, request| {
        Branch::remove(ctx, request)
    }),
    ("/api/merged/branch", |ctx, _, request| {
        Branch::branch(ctx, request)
    }),
    ("/api/merged/clear", |ctx, _, request| {
        Branch::clear(ctx, request)
    }),
    ("/api/merged/branches", |ctx, _, request| {
        Branch::branches(ctx, request)
    }),
];

/// The presses of what a PR needs to merge.
pub struct MergePress;

impl MergePress {
    pub fn routes() -> Router<App> {
        PRESSES.iter().fold(Router::new(), |router, (path, press)| {
            let press = *press;
            router.route(
                path,
                post(
                    move |State(app): State<App>, Json(request): Json<Value>| async move {
                        Self::run(&app, |ctx, dir| press(ctx, dir, &request))
                    },
                ),
            )
        })
    }

    /// Re-run on the row of the failing `check` of `pr` (`POST /api/action check-rerun`): 400 when it did not run it
    /// again.
    pub fn rerun(app: &App, pr: &PrKey, check: &str) -> Response {
        Self::run(app, |ctx, _| {
            let (ok, message) = Checks::press(ctx, pr, check);
            (
                if ok { 200 } else { 400 },
                json!({"ok": ok, "message": message}),
            )
        })
    }

    /// Try the fix again on the check session's call of `pr` (`POST /api/action check-again`): 400 when no such call
    /// waits for you.
    pub fn again(app: &App, pr: &PrKey) -> Response {
        Self::run(app, |ctx, _| {
            let (ok, message) = CheckSession {
                key: &pr.to_string(),
            }
            .again(ctx);
            (
                if ok { 200 } else { 400 },
                json!({"ok": ok, "message": message}),
            )
        })
    }

    /// Try the merge again on `pr`, refused twice (`POST /api/action merge-again`): 400 when no refused merge waits.
    pub fn merge_again(app: &App, pr: &PrKey) -> Response {
        Self::run(app, |ctx, _| {
            let (ok, message) = Merge::again(ctx, &pr.to_string());
            (
                if ok { 200 } else { 400 },
                json!({"ok": ok, "message": message}),
            )
        })
    }

    /// Run one press with the state's context.
    fn run(app: &App, press: impl FnOnce(&mut Ctx, &StateDir) -> (u16, Value)) -> Response {
        let shared = &app.shared;
        let (code, body) = shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            press(&mut ctx, &shared.state_dir)
        });
        (
            StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
            Json(body),
        )
            .into_response()
    }
}
