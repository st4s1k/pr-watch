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
use prw_core::session::Attached;
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::asked::Asked;

const MAX_OPEN: usize = 8;
const MOST_KEYS: usize = 65_536;

#[derive(Default)]
pub struct Terminals {
    open: Mutex<HashMap<String, Box<dyn Attached>>>,
    count: AtomicU64,
}

impl Terminals {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Box<dyn Attached>>> {
        self.open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn with<T>(&self, id: &str, act: impl FnOnce(&dyn Attached) -> T) -> Option<T> {
        self.lock().get(id).map(|open| act(open.as_ref()))
    }

    fn close(&self, id: &str) -> bool {
        let gone = self.lock().remove(id);
        gone.inspect(|open| open.close()).is_some()
    }
}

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
}

pub(crate) fn said(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({"ok": false, "message": message}))).into_response()
}

pub(crate) type Refused = (StatusCode, String);

pub(crate) fn refuse(code: StatusCode, message: &(impl ToString + ?Sized)) -> Refused {
    (code, message.to_string())
}

fn ok() -> Response {
    Json(json!({"ok": true})).into_response()
}

fn size(request: &Value, name: &str, low: u64, high: u64, default: u64) -> u16 {
    let wanted = request[name].as_u64().unwrap_or(default).clamp(low, high);
    u16::try_from(wanted).unwrap_or(u16::MAX)
}

async fn open(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let shared = Arc::clone(&app.shared);
    if shared.terminals.lock().len() >= MAX_OPEN {
        return said(
            StatusCode::CONFLICT,
            &format!("{MAX_OPEN} terminals are open already: close one first"),
        );
    }
    let (state_dir, parts, asked) = (
        shared.state_dir.clone(),
        Arc::clone(&shared.parts),
        request.clone(),
    );
    let found =
        tokio::task::spawn_blocking(move || Asked::of(&asked).running(&state_dir, &*parts)).await;
    let (session, reopened) = match found {
        Ok(Ok(found)) => found,
        Ok(Err((code, message))) => return said(code, &message),
        Err(why) => return said(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
    };
    let (cols, rows) = (
        size(&request, "cols", 20, 400, 80),
        size(&request, "rows", 5, 200, 24),
    );
    let Some(ref host) = session.host else {
        return said(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The terminal did not open: no session host",
        );
    };
    let attaching = shared.parts.sessions().attach(host.as_str(), cols, rows);
    let (relay, out) = match attaching.await {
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
        (
            "x-terminal-claude",
            session
                .conversation
                .as_ref()
                .map_or("", prw_types::ConversationId::as_str),
        ),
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
            relay.resize(cols, rows);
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
