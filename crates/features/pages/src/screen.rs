//! A session's screen card: the host's screen as HTML with its colors (an ended session's last screen, greyed), which
//! htmx asks for again every 2 s while the page shows it. It only shows: no address types into a session.
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use prw_sessions::watch::Watched;
use serde_json::json;

use crate::look::Pages;

/// A session's screen card.
pub struct Screen;

impl Screen {
    pub fn routes() -> Router<Pages> {
        Router::new().route("/session/{id}/screen", get(Self::card))
    }

    /// A session's id is a name the page made: letters, digits and `-_.` only, so it never reaches another file.
    fn fits(id: &str) -> bool {
        (1..=120).contains(&id.len())
            && !id.contains("..")
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }

    /// `GET /session/<id>/screen`: the card; 404 for a session with no screen, live or kept.
    async fn card(State(pages): State<Pages>, Path(id): Path<String>) -> Response {
        let state_dir = pages.state_dir.clone();
        let asked = id.clone();
        let watched = tokio::task::spawn_blocking(move || {
            Self::fits(&asked)
                .then(|| Watched::read(&state_dir, &asked))
                .flatten()
        })
        .await
        .ok()
        .flatten();
        let context = json!({"id": id, "screen": watched.as_ref().map(Watched::context)});
        let mut reply = pages.html("session_screen.html", context);
        if watched.is_none() {
            *reply.status_mut() = StatusCode::NOT_FOUND;
        }
        reply.into_response()
    }
}
