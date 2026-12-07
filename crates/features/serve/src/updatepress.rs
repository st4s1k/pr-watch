use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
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
        let (dir, parts) = (app.shared.state_dir.clone(), Arc::clone(&app.shared.parts));
        let answer = Self::work(move || {
            prw_updates::Updates::of(
                &dir,
                parts.git(),
                parts.branches(),
                parts.programs(),
                parts.notifier(),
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
        let (dir, parts) = (app.shared.state_dir.clone(), Arc::clone(&app.shared.parts));
        Json(
            Self::work(move || {
                prw_updates::Line(
                    &prw_updates::Updates::of(
                        &dir,
                        parts.git(),
                        parts.branches(),
                        parts.programs(),
                        parts.notifier(),
                    )
                    .status(),
                )
                .answer()
            })
            .await,
        )
    }

    async fn apply(State(app): State<App>) -> Response {
        let (dir, parts) = (app.shared.state_dir.clone(), Arc::clone(&app.shared.parts));
        let mut answer = Self::work(move || {
            prw_updates::Updates::of(
                &dir,
                parts.git(),
                parts.branches(),
                parts.programs(),
                parts.notifier(),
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
            if let Err(why) =
                crate::restart::NextServe::of(&shared.state_dir, shared.parts.programs())
                    .start(reopen)
            {
                prw_core::log::action(&format!("serve: not started again after the update: {why}"));
            }
            let _ = shared.quit.send(true);
        });
    }

    async fn whatsnew(
        State(app): State<App>,
        Query(ask): Query<HashMap<String, String>>,
    ) -> Json<Value> {
        let parts = Arc::clone(&app.shared.parts);
        Json(Self::work(move || prw_updates::Updates::whats_new(&ask, parts.git())).await)
    }

    pub async fn follow(shared: Arc<Shared>, mut stop: watch::Receiver<bool>) {
        loop {
            let (dir, parts) = (shared.state_dir.clone(), Arc::clone(&shared.parts));
            if let Ok(true) = tokio::task::spawn_blocking(move || {
                prw_updates::Updates::of(
                    &dir,
                    parts.git(),
                    parts.branches(),
                    parts.programs(),
                    parts.notifier(),
                )
                .tick()
            })
            .await
            {
                Self::restart(Arc::clone(&shared));
            }
            tokio::select! {
                () = tokio::time::sleep(prw_types::clock::real(TURN)) => {}
                _ = stop.changed() => return,
            }
        }
    }
}
