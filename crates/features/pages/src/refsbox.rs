//! Settings › Repos & rules › Reference repos: each saved repo with when it was fetched and what it reads, and Fetch now.
use axum::extract::State;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use prw_core::clock;
use prw_core::statedir::StateDir;
use prw_settings::refs::{self, RefRepos};
use serde_json::{json, Value};

use crate::look::Pages;
use crate::settings::blocking;

/// The reference repos box of Settings.
pub struct RefsBox;

impl RefsBox {
    pub fn routes() -> Router<Pages> {
        Router::new().route("/settings/repos/refs/fetch", post(Self::fetch))
    }

    /// The box: a line per reference repo, and the way to fetch them; `busy` says what the last Fetch now answered.
    pub fn data(state_dir: &StateDir, said: &str) -> Value {
        let now = clock::now();
        let rows: Vec<Value> = RefRepos::of(state_dir).status()
        .iter()
        .map(|record| {
            json!({"name": record["name"], "path": record["path"], "line": refs::line(record, now),
            "bad": !record["error"].is_null()})
        })
        .collect();
        json!({"rows": rows, "said": said})
    }

    async fn fetch(State(pages): State<Pages>) -> Response {
        let dir = pages.state_dir.clone();
        let said = blocking(move || RefRepos::of(&dir).fetch_now()).await;
        let message = said
            .as_ref()
            .and_then(|done| done["message"].as_str())
            .unwrap_or("the fetch did not finish");
        pages.html(
            "tool_refs.html",
            json!({"data": Self::data(&pages.state_dir, message)}),
        )
    }
}
