use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::branches::Branches;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::app::{App, Shared};

const TURN: f64 = 60.0;

pub struct UpdatePress;

impl UpdatePress {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/update/check", post(Self::check))
            .route("/api/update", post(Self::apply))
            .route("/api/update/line", get(Self::line))
            .route("/api/whatsnew", get(Self::whatsnew))
    }

    async fn work(run: impl FnOnce() -> Value + Send + 'static) -> Value {
        tokio::task::spawn_blocking(run)
            .await
            .unwrap_or_else(|why| json!({"ok": false, "message": format!("update failed: {why}")}))
    }

    async fn check(State(app): State<App>) -> Response {
        let dir = app.shared.state_dir.clone();
        let answer = Self::work(move || {
            let git = GitCli::find().ok();
            let github = Github::find().ok();
            prw_updates::Updates::of(
                &dir,
                git.as_ref().map(|git| git as &dyn Git),
                github.as_ref().map(|gh| gh as &dyn Branches),
                &HostPrograms,
                &HostNotifier,
            )
            .look_now()
        })
        .await;
        let code = if answer["ok"] == true {
            StatusCode::OK
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        (code, Json(answer)).into_response()
    }

    async fn line(State(app): State<App>) -> Json<Value> {
        let dir = app.shared.state_dir.clone();
        Json(
            Self::work(move || {
                let git = GitCli::find().ok();
                let github = Github::find().ok();
                prw_updates::Line(
                    &prw_updates::Updates::of(
                        &dir,
                        git.as_ref().map(|git| git as &dyn Git),
                        github.as_ref().map(|gh| gh as &dyn Branches),
                        &HostPrograms,
                        &HostNotifier,
                    )
                    .status(),
                )
                .answer()
            })
            .await,
        )
    }

    async fn apply(State(app): State<App>) -> Response {
        let dir = app.shared.state_dir.clone();
        let mut answer = Self::work(move || {
            let git = GitCli::find().ok();
            let github = Github::find().ok();
            prw_updates::Updates::of(
                &dir,
                git.as_ref().map(|git| git as &dyn Git),
                github.as_ref().map(|gh| gh as &dyn Branches),
                &HostPrograms,
                &HostNotifier,
            )
            .apply(prw_updates::How::Update)
        })
        .await;
        let restarting = answer["updated"] == true && prw_updates::Updates::swapped_app();
        answer["restarting"] = json!(restarting);
        let code = if answer["ok"] == true {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        if restarting {
            Self::restart(Arc::clone(&app.shared));
        }
        (code, Json(answer)).into_response()
    }

    fn restart(shared: Arc<Shared>) {
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let reopen = shared.app.gone(Duration::from_secs(10)).await;
            if let Err(why) = crate::restart::NextServe::of(&shared.state_dir).start(reopen) {
                prw_core::log::action(&format!("serve: not started again after the update: {why}"));
            }
            let _ = shared.quit.send(true);
        });
    }

    async fn whatsnew(Query(ask): Query<HashMap<String, String>>) -> Json<Value> {
        Json(
            Self::work(move || {
                let git = GitCli::find().ok();
                prw_updates::Updates::whats_new(&ask, git.as_ref().map(|git| git as &dyn Git))
            })
            .await,
        )
    }

    pub async fn follow(shared: Arc<Shared>, mut stop: watch::Receiver<bool>) {
        loop {
            let dir = shared.state_dir.clone();
            if let Ok(true) = tokio::task::spawn_blocking(move || {
                let git = GitCli::find().ok();
                let github = Github::find().ok();
                prw_updates::Updates::of(
                    &dir,
                    git.as_ref().map(|git| git as &dyn Git),
                    github.as_ref().map(|gh| gh as &dyn Branches),
                    &HostPrograms,
                    &HostNotifier,
                )
                .tick()
            })
            .await
            {
                Self::restart(Arc::clone(&shared));
            }
            tokio::select! {
                () = tokio::time::sleep(prw_core::clock::real(TURN)) => {}
                _ = stop.changed() => return,
            }
        }
    }
}
