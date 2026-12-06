use prw_core::log;
use prw_core::session::client::Client;
use prw_core::session::ClientError;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_sessions::end::End;
use prw_sessions::page::Page;
use prw_sessions::pulse::Pulse;
use prw_sessions::record::Record;
use prw_sessions::view::View;
use prw_sessions::watch::Watched;
use serde_json::json;
use tokio::sync::watch;

use crate::app::{App, Shared};
use crate::error::Read;

const TICK: Duration = Duration::from_secs(30);

const MOST_KEYS: usize = 65_536;

pub struct SessionRoutes;

impl SessionRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/sessions", get(|s, q| async move { Self::list(s, q) }))
            .route("/api/sessions/screen", get(Self::screen))
            .route("/api/sessions/size", post(Self::size))
            .route("/api/sessions/keys", post(Self::keys))
    }

    fn failed(code: StatusCode, message: &str) -> Response {
        (code, Json(json!({"ok": false, "message": message}))).into_response()
    }

    fn list(State(app): State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
        let page = ask
            .get("page")
            .and_then(|page| page.parse().ok())
            .unwrap_or(1);
        let read = app.shared.reader().and_then(|conn| {
            Page::sheet(
                &app.shared.state_dir,
                app.shared.parts.sessions(),
                &conn,
                page,
            )
            .map_err(Read::from)
        });
        match read {
            Ok(sheet) => Json(sheet).into_response(),
            Err(why) => Self::failed(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
        }
    }

    async fn screen(
        State(app): State<App>,
        Query(ask): Query<HashMap<String, String>>,
    ) -> Response {
        let (state_dir, parts) = (app.shared.state_dir.clone(), Arc::clone(&app.shared.parts));
        let id = ask.get("id").cloned().unwrap_or_default();
        let since = ask.get("since").cloned().unwrap_or_default();
        let watched = tokio::task::spawn_blocking(move || {
            Watched::read(&state_dir, parts.sessions(), &id, &since)
        })
        .await
        .ok()
        .flatten();
        match watched {
            Some(watched) => Json(watched.answer()).into_response(),
            None => Self::failed(StatusCode::NOT_FOUND, "No screen for this session."),
        }
    }

    async fn size(State(app): State<App>, Json(ask): Json<serde_json::Value>) -> Response {
        let state_dir = app.shared.state_dir.clone();
        let id = ask["id"].as_str().unwrap_or_default().to_string();
        let part = |name: &str| ask[name].as_u64().and_then(|n| u16::try_from(n).ok());
        let (Some(cols), Some(rows)) = (part("cols"), part("rows")) else {
            return Self::failed(StatusCode::BAD_REQUEST, "The size needs cols and rows.");
        };
        let asked = id.clone();
        let sized = tokio::task::spawn_blocking(move || {
            Watched::fits(&asked)
                .then(|| asked.parse().ok())
                .flatten()
                .map(|sid| Client::new(&state_dir).resize(&sid, cols, rows))
        })
        .await
        .ok()
        .flatten();
        match sized {
            Some(Ok((cols, rows))) => {
                Json(json!({"ok": true, "was": {"cols": cols, "rows": rows}})).into_response()
            }
            Some(Err(why)) => {
                log::action(&format!("serve: session {id} not sized: {why}"));
                match why {
                    ClientError::NotRunning(_) => {
                        Self::failed(StatusCode::NOT_FOUND, "No such session is running.")
                    }
                    ClientError::Session { .. }
                    | ClientError::BadAnswer { .. }
                    | ClientError::NotAHost(_)
                    | ClientError::Older(_)
                    | ClientError::NoAnswer(_) => {
                        Self::failed(StatusCode::CONFLICT, &why.to_string())
                    }
                }
            }
            None => {
                log::action(&format!(
                    "serve: session {id:?} not sized: no session has that name"
                ));
                Self::failed(StatusCode::NOT_FOUND, "No such session is running.")
            }
        }
    }

    async fn keys(State(app): State<App>, Json(ask): Json<serde_json::Value>) -> Response {
        let parts = Arc::clone(&app.shared.parts);
        let id = ask["id"].as_str().unwrap_or_default().to_string();
        let Some(keys) = ask["keys"]
            .as_str()
            .filter(|keys| !keys.is_empty() && keys.len() <= MOST_KEYS)
            .map(str::to_string)
        else {
            return Self::failed(StatusCode::BAD_REQUEST, "keys: the keys typed, as text.");
        };
        let typed = tokio::task::spawn_blocking(move || {
            Watched::fits(&id)
                .then(|| id.parse().ok())
                .flatten()
                .map(|sid| parts.sessions().press(&sid, keys.as_bytes()))
        })
        .await
        .ok()
        .flatten();
        match typed {
            Some(Ok(())) => Json(json!({"ok": true})).into_response(),
            Some(Err(ClientError::NotRunning(_))) | None => {
                Self::failed(StatusCode::NOT_FOUND, "No such session is running.")
            }
            Some(Err(why)) => Self::failed(StatusCode::CONFLICT, &why.to_string()),
        }
    }

    pub fn end_session(app: &App, id: &str) -> Response {
        let outcome = app.shared.with_db(|conn| {
            let Some(record) = Record::live(conn)
                .map_err(|why| (StatusCode::INTERNAL_SERVER_ERROR, why.to_string()))?
                .into_iter()
                .find(|one| one.id.as_str() == id)
            else {
                return Err((StatusCode::NOT_FOUND, "No such session is running.".into()));
            };
            if Page::job_open(conn, &record) {
                return Err((
                    StatusCode::CONFLICT,
                    "Its job is still open: use Stop instead.".into(),
                ));
            }
            let board = app.shared.parts.board();
            End::of(
                &app.shared.state_dir,
                app.shared.parts.sessions(),
                app.shared.parts.programs(),
                board.signed_in().then_some(board),
            )
            .close(conn, &record)
            .map_err(|why| (StatusCode::INTERNAL_SERVER_ERROR, why.to_string()))
        });
        match outcome {
            Ok(()) => Json(json!({"ok": true})).into_response(),
            Err((code, message)) => Self::failed(code, &message),
        }
    }

    pub fn end_rogue(app: &App, id: &str) -> Response {
        let sheet = app.shared.reader().and_then(|conn| {
            View::of(app.shared.parts.sessions(), &conn)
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
            Some(_) => {
                let Ok(sid) = id.parse() else {
                    return Self::failed(StatusCode::NOT_FOUND, "No such session is running.");
                };
                match app.shared.parts.sessions().end(&sid) {
                    Ok(()) => Json(json!({"ok": true})).into_response(),
                    Err(why) => Self::failed(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
                }
            }
        }
    }

    pub async fn tick(shared: Arc<Shared>, mut stop: watch::Receiver<bool>) {
        loop {
            tokio::select! {
                _ = stop.changed() => return,
                () = tokio::time::sleep(TICK) => {}
            }
            let looking = Arc::clone(&shared);
            let _ = tokio::task::spawn_blocking(move || {
                looking.with_db(|db| {
                    let state_dir = &looking.state_dir;
                    let parts = &*looking.parts;
                    let board = parts.board();
                    let board_opt = board.signed_in().then_some(board);
                    let reaped =
                        End::of(state_dir, parts.sessions(), parts.programs(), board_opt).reap(db);
                    Pulse::new(
                        db,
                        state_dir,
                        parts.sessions(),
                        parts.programs(),
                        parts.claude(),
                        parts.notifier(),
                        board_opt,
                    )
                    .run();
                    reaped
                })
            })
            .await;
        }
    }
}
