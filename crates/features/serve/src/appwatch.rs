use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_action::wire::Args;
use prw_core::here::Here;
use prw_core::open::Target;
use prw_store::power::Power;
use prw_types::window::Window;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::app::{App, Shared};

const MINUTE: f64 = 60.0;
const TURN: f64 = 5.0;
const LOOK: Duration = Duration::from_millis(200);

pub struct AppWatch {
    keep: bool,
    reopen: Option<Window>,
    held: AtomicUsize,
    since: Mutex<Instant>,
    leaving: Mutex<Option<(u32, Window)>>,
}

pub struct AppHold(Arc<AppWatch>);

impl Drop for AppHold {
    fn drop(&mut self) {
        self.0.held.fetch_sub(1, Ordering::SeqCst);
        self.0.rest(prw_types::clock::begin());
    }
}

impl AppWatch {
    pub fn from_args(args: &Args) -> Arc<Self> {
        Arc::new(Self {
            keep: args.has("--app") || args.has("--restarted"),
            reopen: args.flag("--reopen").and_then(Window::from_word),
            held: AtomicUsize::new(0),
            since: Mutex::new(prw_types::clock::begin()),
            leaving: Mutex::new(None),
        })
    }

    pub fn hold(self: &Arc<Self>) -> AppHold {
        self.held.fetch_add(1, Ordering::SeqCst);
        AppHold(Arc::clone(self))
    }

    pub fn due(&self, now: Instant) -> bool {
        if self.held.load(Ordering::SeqCst) > 0 {
            return false;
        }
        let mut since = self
            .since
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if now.saturating_duration_since(*since) < prw_types::clock::real(MINUTE) {
            return false;
        }
        *since = now;
        true
    }

    pub fn rest(&self, now: Instant) {
        *self
            .since
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = now;
    }

    fn take_gone(&self) -> Option<Window> {
        let mut leaving = self
            .leaving
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match *leaving {
            Some((pid, window)) if !prw_types::computer::Computer::alive(pid) => {
                leaving.take().map(|_| window)
            }
            _ => None,
        }
    }

    pub async fn gone(&self, within: Duration) -> Option<Window> {
        let began = prw_types::clock::begin();
        loop {
            if let Some(window) = self.take_gone() {
                return Some(window);
            }
            let said = self
                .leaving
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_some();
            if (!said && self.held.load(Ordering::SeqCst) == 0) || began.elapsed() >= within {
                return None;
            }
            tokio::time::sleep(LOOK).await;
        }
    }
}

pub fn routes() -> Router<App> {
    Router::new().route("/api/app/leaving", post(leaving))
}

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
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((pid, window));
    Json(json!({"ok": true})).into_response()
}

fn open_app(window: Window, why: &str) {
    let Some(bundle) = Here::find().ok().and_then(|here| here.app) else {
        return;
    };
    match Target(&bundle).app(window) {
        Ok(()) => prw_core::log::action(&format!("serve: opened the app ({why})")),
        Err(error) => {
            prw_core::log::action(&format!("serve: the app did not open ({why}): {error}"));
        }
    }
}

pub async fn follow(shared: Arc<Shared>, stop: CancellationToken) {
    let watch = Arc::clone(&shared.app);
    if let Some(window) = watch.reopen {
        open_app(window, "after the update");
    }
    if !watch.keep {
        return;
    }
    loop {
        tokio::select! {
            () = tokio::time::sleep(prw_types::clock::real(TURN)) => {}
            () = stop.cancelled() => return,
        }
        let now = prw_types::clock::begin();
        if Power::of(&shared.state_dir).is_off() {
            watch.rest(now);
        } else if let Some(window) = watch.take_gone() {
            open_app(window, "after the swap");
        } else if watch.due(now) {
            open_app(Window::Hidden, "no app for a minute");
        }
    }
}

#[cfg(test)]
#[path = "tests/appwatch.rs"]
mod tests;
