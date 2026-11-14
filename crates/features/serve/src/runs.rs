//! `GET /api/runs?repo=&pr=`: the passes of a PR, newest first, for the run picker of What it did; with `&at=` (a
//! pass's end) the whole pass: its steps and every row it did.
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use prw_core::clock;
use prw_core::prkey::PrKey;
use prw_reviews::Runs;
use serde_json::json;

use crate::app::App;
use crate::error::Read;

/// The addresses of a PR's passes, for the run picker.
pub struct RunPicker;

impl RunPicker {
    pub fn routes() -> Router<App> {
        Router::new().route("/api/runs", get(Self::answer))
    }

    fn failed(code: StatusCode, message: &str) -> Response {
        (code, Json(json!({"ok": false, "message": message}))).into_response()
    }

    /// A repo's name is a folder's: no slash, and not "." or "..".
    fn is_name(text: &str) -> bool {
        !text.starts_with('.')
            && !text.is_empty()
            && text
                .chars()
                .all(|one| one.is_alphanumeric() || "_.-".contains(one))
    }

    async fn answer(
        State(app): State<App>,
        Query(ask): Query<HashMap<String, String>>,
    ) -> Response {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        let Some(number) = get("pr")
            .parse::<u64>()
            .ok()
            .filter(|_| Self::is_name(get("repo")))
        else {
            return Self::failed(StatusCode::BAD_REQUEST, "no such repo or PR");
        };
        let key = PrKey::new(get("repo"), number).to_string();
        let at = get("at");
        if !at.is_empty() && (at.len() != 20 || clock::parse(at).is_none()) {
            return Self::failed(StatusCode::BAD_REQUEST, "no such time");
        }
        let read = app.shared.reader().and_then(|conn| {
            if at.is_empty() {
                Runs::list(&conn, &key).map(|listed| Some(json!({"runs": listed})))
            } else {
                Runs::one(&conn, &key, at).map(|run| run.map(|run| json!({"run": run})))
            }
            .map_err(Read::from)
        });
        match read {
            Ok(Some(found)) => Json(found).into_response(),
            Ok(None) => Self::failed(StatusCode::NOT_FOUND, "no such run"),
            Err(why) => Self::failed(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
        }
    }
}
