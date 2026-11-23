//! The update's addresses: POST /api/update/check (a look now), POST /api/update (install the newest release; when the
//! app swapped, this prw serve ends a second after the answer and a new one starts from the new app on the same port) and GET
//! /api/whatsnew, and GET /api/update/line (what the window shows of a found release). The loop that looks on its interval
//! and tries the automatic update runs here too (`follow`); a swap it makes restarts serve the same way.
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

/// How often the update's turn comes: the look when it is due, the automatic update between checks.
/// The update's turn, in the clock's seconds.
const TURN: f64 = 60.0;

/// The update's addresses and its loop.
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
        let answer = Self::work(move || prw_updates::Look::of(&dir).look_now()).await;
        let code = if answer["ok"] == true {
            StatusCode::OK
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        (code, Json(answer)).into_response()
    }

    /// The window's update line: the Update button, or why a found release waits, with the dialog's notes.
    async fn line(State(app): State<App>) -> Json<Value> {
        let dir = app.shared.state_dir.clone();
        Json(
            Self::work(move || prw_updates::Line(&prw_updates::Look::of(&dir).status()).answer())
                .await,
        )
    }

    async fn apply(State(app): State<App>) -> Response {
        let dir = app.shared.state_dir.clone();
        let mut answer =
            Self::work(move || prw_updates::Apply::new(&dir, prw_updates::How::Update).run()).await;
        let restarting = answer["updated"] == true && prw_updates::AppSwap::swapped_app();
        answer["restarting"] = json!(restarting);
        let code = if answer["ok"] == true {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        if restarting {
            Self::restart(app.shared.clone());
        }
        (code, Json(answer)).into_response()
    }

    /// This serve ends a second after now and the new app's serve takes its place on the same port and token, whether or
    /// not the app's window runs (a window that runs starts its own as well: the second start finds the first). The old
    /// app's word that it leaves, and its exit, are waited for (10 s at most): the new serve opens the app again, with the
    /// window the old one had.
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
        Json(Self::work(move || prw_updates::WhatsNew::answer(&ask)).await)
    }

    /// The update's turns until Quit.
    pub async fn follow(shared: Arc<Shared>, mut stop: watch::Receiver<bool>) {
        loop {
            let dir = shared.state_dir.clone();
            if let Ok(true) =
                tokio::task::spawn_blocking(move || prw_updates::Auto::new(&dir).tick()).await
            {
                Self::restart(shared.clone());
            }
            tokio::select! {
                _ = tokio::time::sleep(prw_core::clock::real(TURN)) => {}
                _ = stop.changed() => return,
            }
        }
    }
}
