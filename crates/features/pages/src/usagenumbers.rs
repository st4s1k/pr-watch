//! Settings › Usage › Your plan's numbers: what PR Watch used and, with the read on, how much of your plan that is.
//! The part loads when the section opens (reading the plan may take a moment); what it says is prw-usage's.
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use prw_core::statedir::StateDir;
use prw_core::{clock, store};
use serde_json::{json, Value};

use crate::look::Pages;
use crate::settings::blocking;
use crate::usagechart;
use crate::Error;

/// Your plan's numbers in Settings.
pub struct UsageNumbers;

impl UsageNumbers {
    pub fn routes() -> Router<Pages> {
        Router::new().route("/settings/usage/numbers", get(Self::numbers))
    }

    fn answer(state_dir: &StateDir) -> Result<Value, Error> {
        let mut conn = store::open(&state_dir.db())?;
        let passes = prw_sessions::usage::SessionUsage::passes(&conn)?;
        Ok(prw_usage::answer::answer(
            &mut conn,
            state_dir,
            clock::now(),
            &passes,
        )?)
    }

    async fn numbers(State(pages): State<Pages>) -> Response {
        let dir = pages.state_dir.clone();
        let found = blocking(move || Self::answer(&dir))
            .await
            .unwrap_or(Err(Error::NotFinished));
        let data = match found {
            Ok(found) => {
                json!({"loaded": true, "read": found["read"], "lines": found["lines"], "failed": found["failed"],
                "head": found["head"], "waits": found["waits"], "kinds": found["kinds"], "spend": found["spend"], "hint": prw_usage::TURN_ON,
                "chart": if found["chart"].is_null() { Value::Null } else { usagechart::views(&found["chart"]) },
                "error": ""})
            }
            Err(why) => {
                json!({"loaded": true, "read": false, "lines": [], "failed": null, "head": "", "waits": "", "kinds": [], "spend": "", "chart": null, "error": why.to_string()})
            }
        };
        pages.html("tool_usage_numbers.html", json!({"data": data}))
    }
}
