//! The page's terminal: a session's screen in the page (Open terminal on a card). `POST /api/terminal/open` streams
//! the host's screen and then its output; `input`, `resize` and `close` act on an open terminal by its id; `export`
//! writes the session's screen as Markdown. A session whose host ended is resumed first (X-Terminal-Reopened).
//! Localhost and the page's own Origin only (guard.rs).
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::session::{
    client,
    relay::{self, Relay},
};
use prw_core::{paths, store};
use prw_sessions::launch;
use prw_sessions::record::{self, Record};
use serde_json::{json, Value};

use crate::app::{App, Shared};

/// Terminals open at once (tabs, windows).
const MAX_OPEN: usize = 8;
/// The most keys one input carries.
const MOST_KEYS: usize = 65_536;

/// The terminals that are open, by id.
#[derive(Default)]
pub struct Terminals {
    open: Mutex<HashMap<String, Relay>>,
    count: AtomicU64,
}

impl Terminals {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Relay>> {
        self.open
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn with<T>(&self, id: &str, act: impl FnOnce(&Relay) -> T) -> Option<T> {
        self.lock().get(id).map(act)
    }

    /// Takes a terminal out; the window closes and the session goes on. False when it was not open.
    fn close(&self, id: &str) -> bool {
        let gone = self.lock().remove(id);
        gone.inspect(Relay::close).is_some()
    }
}

/// Takes its terminal out when the page stops reading, or the session ends.
struct Closing {
    shared: Arc<Shared>,
    id: String,
}

impl Drop for Closing {
    fn drop(&mut self) {
        self.shared.terminals.close(&self.id);
    }
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/terminal/open", post(open))
        .route("/api/terminal/input", post(input))
        .route("/api/terminal/resize", post(resize))
        .route("/api/terminal/close", post(close))
        .route("/api/terminal/export", post(export))
}

fn said(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({"ok": false, "message": message}))).into_response()
}

/// A request that cannot be answered: the status and the line for the page.
type Refused = (StatusCode, String);

fn refuse(code: StatusCode, message: impl ToString) -> Refused {
    (code, message.to_string())
}

fn ok() -> Response {
    Json(json!({"ok": true})).into_response()
}

/// The session a request names: by its id or its Claude id (`session`), its PR (`repo` and `pr`) or its ticket; the newest.
fn pick(conn: &store::Connection, request: &Value) -> Result<Record, Refused> {
    let pr = match (request["repo"].as_str(), &request["pr"]) {
        (Some(repo), Value::Number(number)) => format!("{repo}#{number}"),
        (Some(repo), Value::String(number)) if !number.is_empty() => format!("{repo}#{number}"),
        _ => String::new(),
    };
    let ticket = request["ticket"].as_str().unwrap_or_default();
    let session = request["session"].as_str().unwrap_or_default();
    // a ticket's "Open terminal" of Start in my session names your session, not the ticket's plan or build
    let yours = |one: &Record| request["mine"] != true || one.kind == prw_sessions::mine::KIND;
    let all = record::all(conn).map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, &why))?;
    all.into_iter()
        .find(|one| {
            (!session.is_empty() && (one.id == session || one.claude == session))
                || (session.is_empty() && !pr.is_empty() && one.pr == pr)
                || (session.is_empty()
                    && pr.is_empty()
                    && !ticket.is_empty()
                    && one.key == ticket
                    && yours(one))
        })
        .ok_or_else(|| {
            refuse(
                StatusCode::NOT_FOUND,
                "nothing to reopen: no session was started for it",
            )
        })
}

fn size(request: &Value, name: &str, low: u64, high: u64, default: u64) -> u16 {
    let wanted = request[name].as_u64().unwrap_or(default).clamp(low, high);
    u16::try_from(wanted).unwrap_or(u16::MAX)
}

/// The session of the request with a host that answers: a session whose host ended is resumed first.
fn running(state_dir: &std::path::Path, request: &Value) -> Result<(Record, bool), Refused> {
    let conn = store::open(&paths::db(state_dir))
        .map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, &why))?;
    let session = pick(&conn, request)?;
    if session.state != "ended" && client::info(state_dir, &session.host).is_ok() {
        return Ok((session, false));
    }
    launch::resume(state_dir, &session.id).map_err(|why| {
        refuse(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The session did not reopen: {why}"),
        )
    })?;
    Ok((session, true))
}

async fn open(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let shared = app.shared.clone();
    if shared.terminals.lock().len() >= MAX_OPEN {
        return said(
            StatusCode::CONFLICT,
            &format!("{MAX_OPEN} terminals are open already: close one first"),
        );
    }
    let (state_dir, asked) = (shared.state_dir.clone(), request.clone());
    let found = tokio::task::spawn_blocking(move || running(&state_dir, &asked)).await;
    let (session, reopened) = match found {
        Ok(Ok(found)) => found,
        Ok(Err((code, message))) => return said(code, &message),
        Err(why) => return said(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
    };
    let (cols, rows) = (
        size(&request, "cols", 20, 400, 80),
        size(&request, "rows", 5, 200, 24),
    );
    let (relay, out) = match relay::open(&shared.state_dir, &session.host, cols, rows).await {
        Ok(opened) => opened,
        Err(why) => {
            return said(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("The terminal did not open: {why}"),
            )
        }
    };
    let id = format!(
        "t{}",
        shared.terminals.count.fetch_add(1, Ordering::Relaxed) + 1
    );
    shared.terminals.lock().insert(id.clone(), relay);
    let closing = Closing {
        shared,
        id: id.clone(),
    };
    let body = futures_util::stream::unfold((out, closing), |(mut out, closing)| async move {
        let chunk = out.recv().await?;
        Some((Ok::<_, Infallible>(Bytes::from(chunk)), (out, closing)))
    });
    let mut response = Response::new(Body::from_stream(body));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    for (name, value) in [
        ("x-terminal-id", id.as_str()),
        ("x-terminal-session", session.id.as_str()),
        ("x-terminal-reopened", if reopened { "1" } else { "0" }),
        ("x-terminal-claude", session.claude.as_str()),
    ] {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(HeaderName::from_static(name), value);
        }
    }
    response
}

async fn input(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let Some(data) = request["data"]
        .as_str()
        .filter(|data| data.len() <= MOST_KEYS)
    else {
        return said(StatusCode::BAD_REQUEST, "data: the keys, as text");
    };
    // `binary`: each character is one byte (a mouse report), not text
    let keys = if request["binary"] == true {
        data.chars()
            .map(|key| u8::try_from(u32::from(key)).unwrap_or(b'?'))
            .collect()
    } else {
        data.as_bytes().to_vec()
    };
    match app
        .shared
        .terminals
        .with(request["id"].as_str().unwrap_or_default(), |relay| {
            relay.keys(keys)
        }) {
        None => said(
            StatusCode::NOT_FOUND,
            "This terminal is closed: open it again from the card.",
        ),
        Some(false) => said(StatusCode::GONE, "The session no longer takes input."),
        Some(true) => ok(),
    }
}

async fn resize(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let (cols, rows) = (
        size(&request, "cols", 20, 400, 80),
        size(&request, "rows", 5, 200, 24),
    );
    match app
        .shared
        .terminals
        .with(request["id"].as_str().unwrap_or_default(), |relay| {
            relay.resize(cols, rows)
        }) {
        Some(()) => ok(),
        None => said(
            StatusCode::NOT_FOUND,
            "This terminal is closed: open it again from the card.",
        ),
    }
}

async fn close(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let closed = app
        .shared
        .terminals
        .close(request["id"].as_str().unwrap_or_default());
    Json(json!({"ok": closed})).into_response()
}

/// The session's screen as Markdown in `exports/<id>.md` of the state folder; its path is the answer.
async fn export(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let state_dir = app.shared.state_dir.clone();
    let written = tokio::task::spawn_blocking(move || {
        let conn = store::open(&paths::db(&state_dir))
            .map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, &why))?;
        let session = pick(&conn, &request)?;
        let screen = client::screen(&state_dir, &session.host).map_err(|_| {
            refuse(
                StatusCode::NOT_FOUND,
                "The session has ended: its screen is gone.",
            )
        })?;
        let lines: Vec<&str> = screen["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let text = format!(
            "# {}\n\n```\n{}\n```\n",
            session.id,
            lines.join("\n").trim_end()
        );
        let folder = state_dir.join("exports");
        let file = folder.join(format!("{}.md", session.id));
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&file, text))
            .map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, why))?;
        Ok::<_, Refused>(file)
    })
    .await;
    match written {
        Ok(Ok(file)) => Json(json!({"ok": true, "path": file})).into_response(),
        Ok(Err((code, message))) => said(code, &message),
        Err(why) => said(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
    }
}
