use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::config::Settings;
use prw_merge::branch::Branch;
use prw_merge::hand::Hand;
use prw_merge::waits::Waits;
use prw_pr::engine::Ctx;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::app::App;
use crate::parts::ServeParts;

type Press = fn(&mut Ctx, &StateDir, &dyn ServeParts, &Value) -> (u16, Value);

const PRESSES: [(&str, Press); 10] = [
    ("/api/approve", |ctx, dir, parts, request| {
        prw_reviews::Approve::of(dir, parts.writes_or())
            .with_account(parts.account())
            .press(ctx, request)
    }),
    ("/api/waits/set", |ctx, _, _, request| {
        Waits::press_set(ctx, request)
    }),
    ("/api/waits/clear", |ctx, _, _, request| {
        Waits::press_clear(ctx, request)
    }),
    ("/api/waits/after/clear", |ctx, _, _, request| {
        Waits::press_after_clear(ctx, request)
    }),
    ("/api/waits/met", |ctx, _, _, request| {
        Waits::press_met(ctx, request)
    }),
    ("/api/merged/remove", |ctx, _, _, request| {
        Branch::remove(ctx, request)
    }),
    ("/api/merged/branch", |ctx, _, parts, request| {
        Branch::branch(ctx, request, parts.branches_or())
    }),
    ("/api/merged/clear", |ctx, _, _, request| {
        Branch::clear(ctx, request)
    }),
    ("/api/merged/branches", |ctx, _, parts, request| {
        Branch::branches(ctx, request, parts.branches_or())
    }),
    ("/api/merged/hand", |ctx, _, _, request| {
        Hand::tick(ctx, request)
    }),
];

pub struct MergePress;

impl MergePress {
    pub fn routes() -> Router<App> {
        PRESSES.iter().fold(Router::new(), |router, (path, press)| {
            let press = *press;
            router.route(
                path,
                post(
                    move |State(app): State<App>, Json(request): Json<Value>| async move {
                        Self::run(&app, |ctx, dir, parts| press(ctx, dir, parts, &request))
                    },
                ),
            )
        })
    }

    fn run(
        app: &App,
        press: impl FnOnce(&mut Ctx, &StateDir, &dyn ServeParts) -> (u16, Value),
    ) -> Response {
        let shared = &app.shared;
        let (code, body) = shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            press(&mut ctx, &shared.state_dir, &*shared.parts)
        });
        (
            StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
            Json(body),
        )
            .into_response()
    }
}
