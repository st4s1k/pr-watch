//! The addresses of the htmx pages: Settings (`settings.rs`), the first run (`setup.rs`), a session's screen
//! (`screen.rs`), the My PRs band (`mine.rs`), the one vendored script and the dashboard's style they wear.
use prw_core::statedir::StateDir;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::look::Pages;
use crate::mine;
use crate::screen;
use crate::settings;
use crate::setup::{self, Setup};
use crate::templates::Templates;

/// The address the live reload's script listens on, outside the token rule while it exists.
pub const LIVE_STREAM: &str = "/_tower-livereload/event-stream";
const HTMX: &[u8] = include_bytes!("../static/htmx.min.js");
/// Places a "?" tooltip and opens it on a tap (`tip.rs`).
const TIP: &str = include_str!("../static/tip.js");

/// The routes of the htmx pages, ready to merge into the listener's router.
pub fn router<S: Clone + Send + Sync + 'static>(
    templates: Arc<Templates>,
    token: &str,
    state_dir: StateDir,
    look_dir: PathBuf,
    first_run: Setup,
) -> Router<S> {
    let live = templates.live();
    let pages = Pages {
        templates,
        token: token.into(),
        state_dir,
        look_dir,
        setup: first_run.clone(),
    };
    let router = Router::new()
        .route("/vendor/htmx.js", get(htmx))
        .route("/tip.js", get(tip))
        .route("/look.css", get(look).with_state(pages.clone()))
        .merge(settings::routes().with_state(pages.clone()))
        .merge(screen::routes().with_state(pages.clone()))
        .merge(mine::routes().with_state(pages.clone()))
        .merge(setup::routes(pages, first_run));
    match live {
        Some(layer) => router
            .route(LIVE_STREAM, get(|| async { StatusCode::NOT_FOUND }))
            .layer(
                layer.request_predicate(|request: &axum::http::Request<axum::body::Body>| {
                    !request.headers().contains_key("hx-request")
                }),
            ),
        None => router,
    }
}

async fn htmx() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        HTMX,
    )
        .into_response()
}

async fn tip() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        TIP,
    )
        .into_response()
}

/// The dashboard's style, for every page that wears it.
async fn look(State(pages): State<Pages>) -> Response {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        pages.stylesheet(),
    )
        .into_response()
}
