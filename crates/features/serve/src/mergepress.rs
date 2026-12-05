use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::branches::Branches;
use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::prwrites::PrWrites;
use prw_core::statedir::StateDir;
use prw_merge::branch::Branch;
use prw_merge::waits::Waits;
use prw_pr::engine::Ctx;
use serde_json::Value;

use crate::app::App;

type Press = fn(&mut Ctx, &StateDir, &Value) -> (u16, Value);

const PRESSES: [(&str, Press); 8] = [
    ("/api/approve", |ctx, dir, request| {
        let github = Github::find();
        let writes = github.as_ref().map(|github| github as &dyn PrWrites);
        prw_reviews::Approve::of(dir, writes).press(ctx, request)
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
        let github = Github::find().map_err(|why| why.to_string());
        let branches = github
            .as_ref()
            .map(|gh| gh as &dyn Branches)
            .map_err(String::as_str);
        Branch::branch(ctx, request, branches)
    }),
    ("/api/merged/clear", |ctx, _, request| {
        Branch::clear(ctx, request)
    }),
    ("/api/merged/branches", |ctx, _, request| {
        let github = Github::find().map_err(|why| why.to_string());
        let branches = github
            .as_ref()
            .map(|gh| gh as &dyn Branches)
            .map_err(String::as_str);
        Branch::branches(ctx, request, branches)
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
                        Self::run(&app, |ctx, dir| press(ctx, dir, &request))
                    },
                ),
            )
        })
    }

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
