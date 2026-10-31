//! Settings › Usage › Your plan's numbers: what PR Watch used and, with the read on, how much of your plan that is.
//! The part loads when the section opens (reading the plan may take a moment); what it says is prw-usage's.
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use prw_core::{clock, paths, store};
use serde_json::{json, Value};

use crate::look::Pages;
use crate::settings::blocking;

pub fn routes() -> Router<Pages> {
    Router::new().route("/settings/usage/numbers", get(numbers))
}

fn answer(state_dir: &std::path::Path) -> Result<Value, String> {
    let mut conn = store::open(&paths::db(state_dir))?;
    let passes = prw_sessions::usage::passes(&conn).map_err(|why| why.line)?;
    prw_usage::answer::answer(&mut conn, state_dir, clock::now(), &passes).map_err(|why| why.line)
}

async fn numbers(State(pages): State<Pages>) -> Response {
    let dir = pages.state_dir.clone();
    let found = blocking(move || answer(&dir))
        .await
        .unwrap_or_else(|| Err("the read did not finish".into()));
    let data = match found {
        Ok(found) => {
            json!({"loaded": true, "read": found["read"], "lines": found["lines"], "failed": found["failed"],
                "head": found["head"], "waits": found["waits"], "kinds": found["kinds"], "spend": found["spend"],
                "error": ""})
        }
        Err(why) => {
            json!({"loaded": true, "read": false, "lines": [], "failed": null, "head": "", "waits": "", "kinds": [], "spend": "", "error": why})
        }
    };
    pages.html("tool_usage_numbers.html", json!({"data": data}))
}
