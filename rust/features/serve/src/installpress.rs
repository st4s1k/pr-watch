//! Uninstall on the page: POST /api/setup/uninstall `{keep, inApp}` runs what `prw uninstall` runs, answers with what
//! it did and what still runs, and then this prw serve stops. `{preview: true}` is a page from before asking what
//! would hold: nothing does.
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_install::uninstall::{self, Ask};
use serde_json::{json, Value};

use crate::app::App;

async fn uninstall(State(app): State<App>, Json(request): Json<Value>) -> Response {
    if request["preview"] == json!(true) {
        return Json(json!({"ok": true, "holds": [], "errors": []})).into_response();
    }
    let dir = app.shared.state_dir.clone();
    let ask = Ask {
        keep: request["keep"]
            .as_bool()
            .unwrap_or(!request["purge"].as_bool().unwrap_or(false)),
        dry: false,
        leave_app: request["inApp"] == json!(true),
    };
    let done = tokio::task::spawn_blocking(move || uninstall::run(&dir, &ask))
        .await
        .map_err(|why| why.to_string())
        .and_then(|done| done);
    match done {
        Ok(done) => {
            let shared = app.shared.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let _ = shared.quit.send(true);
            });
            Json(json!({
                "ok": true, "lines": done.lines, "left": done.left, "nothingLeft": done.left.is_empty(),
            }))
            .into_response()
        }
        Err(why) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "lines": [why]})),
        )
            .into_response(),
    }
}

pub fn routes() -> Router<App> {
    Router::new().route("/api/setup/uninstall", post(uninstall))
}
