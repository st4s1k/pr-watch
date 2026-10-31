//! The addresses of the htmx pages: Settings' sections with their Advanced folds, and the one vendored script.
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use prw_core::{clock, memory, paths, store};
use serde::Deserialize;
use serde_json::json;

use crate::look::Pages;
use crate::sections::{self, Section, SECTIONS};
use crate::setup::{self, Setup};
use crate::templates::Templates;

/// The address the live reload's script listens on, outside the token rule while it exists.
pub const LIVE_STREAM: &str = "/_tower-livereload/event-stream";
const HTMX: &[u8] = include_bytes!("../static/htmx.min.js");

/// The routes of the htmx pages, ready to merge into the listener's router.
pub fn router<S: Clone + Send + Sync + 'static>(
    templates: Arc<Templates>,
    token: &str,
    state_dir: PathBuf,
    look_dir: PathBuf,
    first_run: Setup,
) -> Router<S> {
    let live = templates.live();
    let pages = Pages {
        templates,
        token: token.into(),
        state_dir,
        look_dir,
    };
    let router = Router::new()
        .route("/settings", get(index))
        .route("/settings/{section}", get(section))
        .route("/settings/{section}/fold", post(fold))
        .route("/vendor/htmx.js", get(htmx))
        .with_state(pages.clone())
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

fn fold_key(section: &Section) -> String {
    format!("fold.settings.{}", section.key)
}

fn is_open(pages: &Pages, section: &Section) -> bool {
    store::open(&paths::db(&pages.state_dir))
        .ok()
        .and_then(|db| memory::get(&db, &fold_key(section)).ok().flatten())
        .is_some_and(|value| value == "open")
}

fn page(pages: &Pages, template: &str, section: &Section) -> Response {
    pages.html(
        template,
        json!({
            "sections": SECTIONS.iter().map(|s| json!({"key": s.key, "label": s.label})).collect::<Vec<_>>(),
            "section": {"key": section.key, "label": section.label, "first": section.first, "advanced": section.advanced},
            "open": is_open(pages, section),
        }),
    )
}

async fn index(State(pages): State<Pages>) -> Redirect {
    Redirect::to(&format!("/settings/general?t={}", pages.token))
}

async fn section(State(pages): State<Pages>, Path(key): Path<String>) -> Response {
    match sections::find(&key) {
        Some(section) => page(&pages, "settings.html", section),
        None => (StatusCode::NOT_FOUND, "No such section.").into_response(),
    }
}

#[derive(Deserialize)]
struct Fold {
    open: String,
}

/// A fold's toggle: `open=1` or `open=0`, kept in the page's memory; the answer is the fold's new summary.
async fn fold(
    State(pages): State<Pages>,
    Path(key): Path<String>,
    Form(asked): Form<Fold>,
) -> Response {
    let Some(section) = sections::find(&key) else {
        return (StatusCode::NOT_FOUND, "No such section.").into_response();
    };
    let value = match asked.open.as_str() {
        "1" => "open",
        "0" => "closed",
        _ => return (StatusCode::BAD_REQUEST, "open is 1 or 0.").into_response(),
    };
    let kept = store::open(&paths::db(&pages.state_dir)).and_then(|mut db| {
        memory::set(&mut db, &fold_key(section), value, clock::now()).map_err(|why| why.line)
    });
    match kept {
        Ok(()) => page(&pages, "fold_summary.html", section),
        Err(said) => (StatusCode::INTERNAL_SERVER_ERROR, said).into_response(),
    }
}

async fn htmx() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        HTMX,
    )
        .into_response()
}
