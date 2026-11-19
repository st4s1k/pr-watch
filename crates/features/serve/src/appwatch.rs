//! Serve never runs without its app. The app (or an update's restart) starts serve with `--app` or `--restarted`;
//! such a serve opens the app when no app stream (`/api/stream?app=1`) has been held for a minute, then waits another
//! minute. An update's restart waits for the old app to say it leaves (POST /api/app/leaving) and to be gone, then
//! the new serve opens the app with the window the old one had (`--reopen`). A swap made outside serve: the same
//! serve opens the app at its next turn. A serve started by hand never opens an app.
#![allow(clippy::disallowed_methods)] // stray: the clock and the test's child have no owner item yet
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::here::Here;
use prw_core::open::{self, Window};
use prw_core::power::Power;
use prw_core::wire::Args;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::app::{App, Shared};

/// How long no app stream may be missing, in the clock's seconds.
const MINUTE: f64 = 60.0;
/// How often the minute rule looks, in the clock's seconds.
const TURN: f64 = 5.0;
const LOOK: Duration = Duration::from_millis(200);

pub struct AppWatch {
    /// This serve was started by the app or an update: it keeps an app.
    keep: bool,
    /// The update's restart: open the app once at the start, with this window.
    reopen: Option<Window>,
    held: AtomicUsize,
    /// Since when no app stream is held, or since the last open.
    since: Mutex<Instant>,
    /// The old app's word before an update's swap: its pid and whether its window was open.
    leaving: Mutex<Option<(u32, Window)>>,
}

/// One app stream that is open; its end starts the minute.
pub struct AppHold(Arc<AppWatch>);

impl Drop for AppHold {
    fn drop(&mut self) {
        self.0.held.fetch_sub(1, Ordering::SeqCst);
        self.0.rest(Instant::now());
    }
}

impl AppWatch {
    pub fn from_args(args: &Args) -> Arc<Self> {
        Arc::new(Self {
            keep: args.has("--app") || args.has("--restarted"),
            reopen: args.flag("--reopen").and_then(Window::from_word),
            held: AtomicUsize::new(0),
            since: Mutex::new(Instant::now()),
            leaving: Mutex::new(None),
        })
    }

    /// True when an app stream is held: an app is there to hear a request.
    pub fn open(&self) -> bool {
        self.held.load(Ordering::SeqCst) > 0
    }

    pub fn hold(self: &Arc<Self>) -> AppHold {
        self.held.fetch_add(1, Ordering::SeqCst);
        AppHold(self.clone())
    }

    /// True when no app stream has been held for a minute. A true answer starts the next minute.
    pub fn due(&self, now: Instant) -> bool {
        if self.held.load(Ordering::SeqCst) > 0 {
            return false;
        }
        let mut since = self.since.lock().unwrap_or_else(|p| p.into_inner());
        if now.saturating_duration_since(*since) < prw_core::clock::real(MINUTE) {
            return false;
        }
        *since = now;
        true
    }

    /// The minute starts again from `now`.
    pub fn rest(&self, now: Instant) {
        *self.since.lock().unwrap_or_else(|p| p.into_inner()) = now;
    }

    /// The old app's window, once its pid has gone; the word is taken, so it opens one app only.
    fn take_gone(&self) -> Option<Window> {
        let mut leaving = self.leaving.lock().unwrap_or_else(|p| p.into_inner());
        match *leaving {
            Some((pid, window)) if !prw_core::computer::Computer::alive(pid) => {
                leaving.take().map(|_| window)
            }
            _ => None,
        }
    }

    /// Waits until the old app's pid has gone and gives the window it had. None: no old app is there to wait for, or it
    /// did not go within `within`.
    pub async fn gone(&self, within: Duration) -> Option<Window> {
        let ends = Instant::now() + within;
        loop {
            if let Some(window) = self.take_gone() {
                return Some(window);
            }
            let said = self
                .leaving
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_some();
            if (!said && self.held.load(Ordering::SeqCst) == 0) || Instant::now() >= ends {
                return None;
            }
            tokio::time::sleep(LOOK).await;
        }
    }
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/app/leaving", post(leaving))
        .route("/api/app/ui-kit", post(ui_kit))
}

/// POST /api/app/ui-kit: asks the app to show the UI kit in its own window (a `ui-kit` message on its stream).
async fn ui_kit(State(app): State<App>) -> Response {
    if !app.shared.app.open() {
        let said = json!({"ok": false, "message": "the PR Watch app is not open: open it, then run prw ui-kit again"});
        return (StatusCode::CONFLICT, Json(said)).into_response();
    }
    let _ = app.shared.hub.send(r#"{"kind":"ui-kit"}"#.into());
    Json(json!({"ok": true})).into_response()
}

/// POST /api/app/leaving {"pid": N, "window": "shown"}: the app is about to quit for an update.
async fn leaving(State(app): State<App>, Json(body): Json<Value>) -> Response {
    let pid = body["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok());
    let window = body["window"].as_str().and_then(Window::from_word);
    let (Some(pid), Some(window)) = (pid, window) else {
        let said = json!({"ok": false, "message": "needs pid and window (shown or hidden)"});
        return (StatusCode::BAD_REQUEST, Json(said)).into_response();
    };
    *app.shared
        .app
        .leaving
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = Some((pid, window));
    Json(json!({"ok": true})).into_response()
}

/// Opens the app of this copy; a checkout has none and nothing opens.
fn open_app(window: Window, why: &str) {
    let Some(bundle) = Here::find().ok().and_then(|here| here.app) else {
        return;
    };
    match open::app(&bundle, window) {
        Ok(()) => prw_core::log::action(&format!("serve: opened the app ({why})")),
        Err(error) => {
            prw_core::log::action(&format!("serve: the app did not open ({why}): {error}"))
        }
    }
}

/// The minute rule's turns until Quit.
pub async fn follow(shared: Arc<Shared>, mut stop: watch::Receiver<bool>) {
    let watch = shared.app.clone();
    if let Some(window) = watch.reopen {
        open_app(window, "after the update");
    }
    if !watch.keep {
        return;
    }
    loop {
        tokio::select! {
            _ = tokio::time::sleep(prw_core::clock::real(TURN)) => {}
            _ = stop.changed() => return,
        }
        let now = Instant::now();
        if Power::of(&shared.state_dir).is_off() {
            watch.rest(now);
        } else if let Some(window) = watch.take_gone() {
            // an app that quit for a swap serve's restart does not make (`prw update apply`)
            open_app(window, "after the swap");
        } else if watch.due(now) {
            open_app(Window::Hidden, "no app for a minute");
        }
    }
}

#[cfg(test)]
#[path = "tests/appwatch.rs"]
mod tests;
