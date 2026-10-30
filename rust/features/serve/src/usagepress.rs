//! The Usage tab of Settings: `GET /api/usage`, your plan's numbers (only with the read on) and PR Watch's share of
//! them. What it says is in prw-usage.
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use prw_core::{clock, paths, store};
use serde_json::{json, Value};

use crate::app::App;

async fn usage(State(app): State<App>) -> Json<Value> {
    let dir = app.shared.state_dir.clone();
    let answer = tokio::task::spawn_blocking(move || {
        let mut conn = store::open(&paths::db(&dir)).map_err(|why| why.to_string())?;
        let passes = prw_sessions::usage::passes(&conn).map_err(|why| why.line)?;
        prw_usage::answer::answer(&mut conn, &dir, clock::now(), &passes).map_err(|why| why.line)
    })
    .await;
    Json(match answer {
        Ok(Ok(found)) => found,
        Ok(Err(why)) => json!({"ok": false, "message": why}),
        Err(_) => json!({"ok": false, "message": "the usage read did not finish"}),
    })
}

pub fn routes() -> Router<App> {
    Router::new().route("/api/usage", get(usage))
}
