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
        Router::new()
            .route("/api/runs", get(Self::answer))
            .route("/api/did", get(Self::did))
    }

    /// `GET /api/did?repo=&pr=`: the PR's passes as the native window's picker words them, `{runs: [{at, label, tone,
    /// findings}], pick}` (`pick` is the pass shown while none runs: the newest with findings, else the newest); with `&at=` the
    /// pass's panel, `{panel}`, worded as a card's What it did is (`prw_cards::Did`).
    async fn did(State(app): State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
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
        let now = clock::now();
        let read = app.shared.reader().and_then(|conn| {
            if at.is_empty() {
                Runs::list(&conn, &key)
                    .map(|listed| Some(Self::picker(&listed, now)))
                    .map_err(Read::from)
            } else {
                Runs::one(&conn, &key, at)
                    .map(|run| run.map(|run| Self::panel(&key, &run, now)))
                    .map_err(Read::from)
            }
        });
        match read {
            Ok(Some(found)) => Json(found).into_response(),
            Ok(None) => Self::failed(StatusCode::NOT_FOUND, "no such run"),
            Err(why) => Self::failed(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
        }
    }

    /// The runs as the picker lists them, newest first: "yesterday 20:10 · 9c5502d · 2 findings", amber with findings.
    fn picker(listed: &[serde_json::Value], now: i64) -> serde_json::Value {
        let text =
            |run: &serde_json::Value, name: &str| run[name].as_str().unwrap_or("").to_string();
        let runs: Vec<serde_json::Value> = listed
            .iter()
            .map(|run| {
                let when = clock::parse(&text(run, "at")).map_or(String::new(), |at| clock::when(at, now));
                let label = [when, text(run, "head"), text(run, "outcome")]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ");
                let findings = run["findings"].as_i64().unwrap_or(0);
                json!({"at": run["at"], "label": label, "tone": if findings > 0 { "amber" } else { "" }, "findings": findings})
            })
            .collect();
        let pick = runs
            .iter()
            .find(|run| run["findings"].as_i64().unwrap_or(0) > 0)
            .or(runs.first())
            .map(|run| run["at"].clone());
        json!({"runs": runs, "pick": pick})
    }

    /// One run as the panel of What it did: its steps and rows, with its outcome as the result.
    fn panel(key: &str, run: &serde_json::Value, now: i64) -> serde_json::Value {
        let done = json!({
            "steps": run["steps"], "did": run["did"], "title": run["title"],
            "startedAt": run["startedAt"], "endedAt": run["endedAt"], "head": run["head"],
        });
        let given = json!({
            "key": key, "running": false, "done": done,
            "result": {"tone": run["tone"], "words": run["outcome"]},
        });
        json!({"panel": prw_cards::Did::panel(&given, now)})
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
