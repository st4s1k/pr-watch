//! Settings › Tickets › Jira moves: the statuses of the project, read from Jira and kept. The part loads when the
//! section opens; Read again asks Jira now.
use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use prw_core::{paths, store};
use serde_json::{json, Value};

use crate::look::Pages;
use crate::settings::blocking;

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/tickets/statuses", get(kept))
        .route("/settings/tickets/statuses/read", post(again))
}

/// The time of day in a stamp like `2026-11-02T09:00:00Z`; the stamp itself when it has no time.
fn clock_of(stamp: &str) -> &str {
    stamp.get(11..16).unwrap_or(stamp)
}

async fn part(pages: &Pages, fresh: bool) -> Response {
    let (dir, moves) = (pages.state_dir.clone(), pages.setup.tickets.jira_moves);
    let read = blocking(move || {
        let mut conn = store::open(&paths::db(&dir))?;
        Ok::<Value, String>(moves(&dir, &mut conn, fresh))
    })
    .await
    .unwrap_or_else(|| Err("the read did not finish".into()));
    let data = match read {
        Ok(found) => json!({"loaded": true, "names": found["names"], "projects": found["projects"],
            "at": found["at"].as_str().map(clock_of).unwrap_or_default(), "error": ""}),
        Err(why) => json!({"loaded": true, "names": [], "projects": [], "at": "", "error": why}),
    };
    pages.html("tool_statuses.html", json!({"data": data}))
}

async fn kept(State(pages): State<Pages>) -> Response {
    part(&pages, false).await
}

async fn again(State(pages): State<Pages>) -> Response {
    part(&pages, true).await
}
