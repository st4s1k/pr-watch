//! Uninstall on the page: POST /api/setup/uninstall `{keep, inApp}` runs what `prw uninstall` runs, answers with what
//! it did and what still runs, and then this prw serve stops. `{preview: true}` is a page from before asking what
//! would hold: nothing does. Settings' Uninstall button (prw-pages) runs the same `run`.
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_install::uninstall::{Ask, Outcome, Uninstall as Removal};
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::error::Uninstall;

/// The Uninstall press.
pub struct InstallPress;

impl InstallPress {
    /// Uninstall, then stop this prw serve a second after the answer went out.
    pub async fn run(shared: Arc<Shared>, ask: Ask) -> Result<Outcome, Uninstall> {
        let dir = shared.state_dir.clone();
        let done = tokio::task::spawn_blocking(move || Removal::new(&dir, &ask).run()).await??;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let _ = shared.quit.send(true);
        });
        Ok(done)
    }

    async fn uninstall(State(app): State<App>, Json(request): Json<Value>) -> Response {
        if request["preview"] == json!(true) {
            return Json(json!({"ok": true, "holds": [], "errors": []})).into_response();
        }
        let ask = Ask {
            keep: request["keep"]
                .as_bool()
                .unwrap_or(!request["purge"].as_bool().unwrap_or(false)),
            dry: false,
            leave_app: request["inApp"] == json!(true),
        };
        match Self::run(app.shared.clone(), ask).await {
        Ok(done) => Json(json!({
            "ok": true, "lines": done.lines, "left": done.left, "nothingLeft": done.left.is_empty(),
        }))
        .into_response(),
        Err(why) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "lines": [why.to_string()]})),
        )
            .into_response(),
    }
    }

    pub fn routes() -> Router<App> {
        Router::new().route("/api/setup/uninstall", post(Self::uninstall))
    }
}
