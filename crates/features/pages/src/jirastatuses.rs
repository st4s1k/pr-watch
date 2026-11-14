//! Settings › Tickets › Jira moves: the statuses of the project, read from Jira and kept. The part loads when the
//! section opens; Read again asks Jira now. The read's time is the Mac's, and a read that failed is said.
use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use prw_core::{clock, store};
use serde_json::{json, Value};

use crate::error::Error;
use crate::look::Pages;
use crate::settings::blocking;

/// The Jira statuses part of Settings.
pub struct JiraStatuses;

impl JiraStatuses {
    pub fn routes() -> Router<Pages> {
        Router::new()
            .route("/settings/tickets/statuses", get(Self::kept))
            .route("/settings/tickets/statuses/read", post(Self::again))
    }

    /// The Mac's time of day of a stamp like `2026-11-02T09:00:00Z`; the stamp itself when it does not parse.
    fn clock_of(stamp: &str) -> String {
        clock::parse(stamp).map_or_else(|| stamp.to_string(), clock::local_time)
    }

    /// The red line of a read that failed, "" when Jira gave the statuses. `kept`: an earlier read's list is still shown.
    fn refused(why: &str, kept: bool) -> String {
        match (why.is_empty(), kept) {
            (true, _) => String::new(),
            (false, true) => {
                format!("The read from Jira failed: {why}. The lists keep the last read.")
            }
            (false, false) => format!("The read from Jira failed: {why}."),
        }
    }

    async fn part(pages: &Pages, fresh: bool) -> Response {
        let (dir, moves) = (pages.state_dir.clone(), pages.setup.tickets.jira_moves);
        let read = blocking(move || {
            let mut conn = store::open(&dir.db())?;
            Ok::<Value, Error>(moves(&dir, &mut conn, fresh))
        })
        .await
        .unwrap_or(Err(Error::NotFinished));
        let data = match read {
            Ok(found) => {
                let at = found["at"].as_str().map(Self::clock_of).unwrap_or_default();
                let error = Self::refused(found["failed"].as_str().unwrap_or(""), !at.is_empty());
                json!({"loaded": true, "names": found["names"], "projects": found["projects"], "at": at, "error": error})
            }
            Err(why) => {
                json!({"loaded": true, "names": [], "projects": [], "at": "", "error": why.to_string()})
            }
        };
        pages.html("tool_statuses.html", json!({"data": data}))
    }

    async fn kept(State(pages): State<Pages>) -> Response {
        Self::part(&pages, false).await
    }

    async fn again(State(pages): State<Pages>) -> Response {
        Self::part(&pages, true).await
    }
}
