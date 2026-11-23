//! The Sessions sheet's addresses: every session prw started, live or ended, and any host no record knows, with
//! End it for a host nothing owns, and a session's screen for the window (view only). The sessions' state is read from
//! pr-watch.db, which the hooks write.
use prw_core::session::client::Client;
use std::collections::HashMap;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use prw_sessions::end::End;
use prw_sessions::page::Page;
use prw_sessions::pulse::Pulse;
use prw_sessions::view::View;
use prw_sessions::watch::Watched;
use serde_json::json;
use tokio::sync::watch;

use crate::app::{App, Shared};
use crate::error::Read;

/// How often the sessions are looked over: hosts gone, sessions idle too long.
const TICK: Duration = Duration::from_secs(30);

/// The Sessions sheet's addresses and its watch.
pub struct SessionRoutes;

impl SessionRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/sessions", get(Self::list))
            .route("/api/sessions/screen", get(Self::screen))
    }

    fn failed(code: StatusCode, message: &str) -> Response {
        (code, Json(json!({"ok": false, "message": message}))).into_response()
    }

    /// `GET /api/sessions?page=`: one page of the Sessions sheet, as the page draws it.
    async fn list(State(app): State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
        let page = ask
            .get("page")
            .and_then(|page| page.parse().ok())
            .unwrap_or(1);
        let read = app
            .shared
            .reader()
            .and_then(|conn| Page::sheet(&app.shared.state_dir, &conn, page).map_err(Read::from));
        match read {
            Ok(sheet) => Json(sheet).into_response(),
            Err(why) => Self::failed(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
        }
    }

    /// `GET /api/sessions/screen?id=`: a session's screen as rows of runs with their hues and marks, as the window draws it;
    /// the host's while it runs, else the last one it kept. View only: nothing here sends a key. 404 for a session with
    /// no screen.
    async fn screen(
        State(app): State<App>,
        Query(ask): Query<HashMap<String, String>>,
    ) -> Response {
        let state_dir = app.shared.state_dir.clone();
        let id = ask.get("id").cloned().unwrap_or_default();
        let watched = tokio::task::spawn_blocking(move || Watched::read(&state_dir, &id))
            .await
            .ok()
            .flatten();
        match watched {
            Some(watched) => Json(watched.answer()).into_response(),
            None => Self::failed(StatusCode::NOT_FOUND, "No screen for this session."),
        }
    }

    /// `POST /api/action {"action": "end-rogue", "tmux"}`: ends the host in the window `id`, one no live record knows.
    /// A host with a live record is never called rogue.
    pub async fn end_rogue(app: &App, id: &str) -> Response {
        let sheet = app.shared.reader().and_then(|conn| {
            View::of(&app.shared.state_dir, &conn)
                .sheet()
                .map_err(Read::from)
        });
        let Ok(sheet) = sheet else {
            return Self::failed(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the sessions cannot be read",
            );
        };
        match sheet
            .iter()
            .find(|one| one["id"] == id && one["live"] == true)
        {
            None => Self::failed(StatusCode::NOT_FOUND, "No such session is running."),
            Some(one) if one["rogue"] != true => Self::failed(
                StatusCode::CONFLICT,
                "A session of PR Watch is not ended here.",
            ),
            Some(_) => match Client::new(&app.shared.state_dir).end(id) {
                Ok(()) => Json(json!({"ok": true})).into_response(),
                Err(why) => Self::failed(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
            },
        }
    }

    /// Looks the sessions over every `TICK` until Quit: a record whose host is gone ends, an idle one is closed, and the
    /// session watch takes its minute's turn.
    pub async fn tick(shared: std::sync::Arc<Shared>, mut stop: watch::Receiver<bool>) {
        loop {
            tokio::select! {
                _ = stop.changed() => return,
                _ = tokio::time::sleep(TICK) => {}
            }
            let looking = shared.clone();
            let _ = tokio::task::spawn_blocking(move || {
                looking.with_db(|db| {
                    let reaped = End::of(&looking.state_dir).reap(db);
                    Pulse::new(db, &looking.state_dir).run();
                    reaped
                })
            })
            .await;
        }
    }
}
