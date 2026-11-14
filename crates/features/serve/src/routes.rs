//! The addresses prw serve answers. An address no item has added yet answers 404 with one line.
use std::fs;

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Json, Router};
use prw_core::keep;
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::app::{App, Shared};
use crate::guard::{self, FONTS};
use crate::{page, stream};

const VENDOR: [(&str, &str); 3] = [
    ("xterm.js", "text/javascript; charset=utf-8"),
    ("addon-fit.js", "text/javascript; charset=utf-8"),
    ("xterm.css", "text/css; charset=utf-8"),
];
/// A key of the look and the test of its value.
type Keep = (&'static str, fn(&str) -> bool);

/// The look the pages keep, and the shape of each value.
const LOOK: [Keep; 4] = [
    ("theme", |v| {
        (1..=24).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase())
    }),
    ("motion", |v| v == "reduce" || v == "full"),
    ("sideWidth", |v| {
        (1..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit())
    }),
    ("whatsNewSeen", |v| {
        (1..=40).contains(&v.len())
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
    }),
];

/// The routes of one listener, behind the guard.
pub fn router(app: App) -> Router {
    let pages = prw_pages::Pages {
        templates: app.shared.templates.clone(),
        token: app.shared.token.clone(),
        state_dir: app.shared.state_dir.clone(),
        look_dir: app.shared.pages.clone(),
        setup: crate::firstrun::setup(&app),
    };
    let for_gallery = pages.clone();
    Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route(
            "/panel",
            get(|State(app): State<App>| async move { html(&app, "index.html") }),
        )
        .route(
            "/gallery",
            get(move |State(app): State<App>| async move { gallery(&app, &for_gallery) }),
        )
        .route("/logs", get(logs))
        .route("/vendor/{file}", get(vendor))
        .route("/fonts/{file}", get(font))
        .route("/api/later", get(later))
        .route("/api/stream", get(events))
        .route("/api/ui", axum::routing::post(save_look))
        .route("/api/phone", get(phone).post(phone_switch))
        .route("/api/quit", axum::routing::post(quit))
        .merge(prw_pages::router(pages))
        .merge(crate::appwatch::routes())
        .merge(crate::action::routes())
        .merge(crate::cards::routes())
        .merge(crate::chatroutes::routes())
        .merge(crate::exportpress::routes())
        .merge(crate::fixpress::routes())
        .merge(crate::installpress::routes())
        .merge(crate::mergepress::routes())
        .merge(crate::reports::routes())
        .merge(crate::runs::routes())
        .merge(crate::sessions::routes())
        .merge(crate::settingspress::routes())
        .merge(crate::terminal::routes())
        .merge(crate::tickets::routes())
        .merge(crate::instructroutes::routes())
        .merge(crate::updatepress::routes())
        .merge(crate::usagepress::routes())
        .fallback(not_yet)
        .with_state(app.clone())
        .layer(from_fn_with_state(app, guard::check))
}

fn title(app: &App) -> String {
    fs::read_to_string(app.shared.state_dir.config())
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|config| config["title"].as_str().map(String::from))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "PR Watch".into())
}

/// The saved look as the JSON the page paints in.
pub fn look(shared: &Shared) -> Value {
    let kept = shared
        .with_db(|db| keep::serve_get(db, "ui"))
        .ok()
        .flatten();
    let saved: Value = kept
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}));
    let mut ui = serde_json::Map::new();
    for (key, fits) in LOOK {
        if let Some(value) = saved[key].as_str().filter(|value| fits(value)) {
            ui.insert(key.into(), json!(value));
        }
    }
    Value::Object(ui)
}

fn body(app: &App, name: &str) -> String {
    page::page(
        &app.shared.pages,
        name,
        &look(&app.shared).to_string(),
        &title(app),
    )
}

fn html(app: &App, name: &str) -> Response {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        body(app, name),
    )
        .into_response()
}

/// The parts catalogue: the page, with the template parts drawn by their templates (`</` written `<\/`, so a part's
/// markup cannot end the script).
fn gallery(app: &App, pages: &prw_pages::Pages) -> Response {
    let parts = prw_pages::gallery::drawn(pages).to_string();
    let page =
        body(app, "gallery.html").replace("/*{{TEMPLATE_PARTS}}*/[]", &parts.replace("</", "<\\/"));
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], page).into_response()
}

async fn index(State(app): State<App>) -> Response {
    if !app.shared.state_dir.config().is_file() {
        return Redirect::to(&format!("/setup?t={}", app.shared.token)).into_response();
    }
    html(&app, "index.html")
}

async fn logs(State(app): State<App>) -> Redirect {
    Redirect::to(&format!("/?t={}#logs/events", app.shared.token))
}

async fn vendor(State(app): State<App>, Path(file): Path<String>) -> Response {
    let Some((_, kind)) = VENDOR.iter().find(|(name, _)| *name == file) else {
        return not_yet().await;
    };
    match fs::read(app.shared.pages.join("vendor").join(&file)) {
        Ok(bytes) => ([(header::CONTENT_TYPE, *kind)], bytes).into_response(),
        Err(_) => not_yet().await,
    }
}

async fn font(State(app): State<App>, Path(file): Path<String>) -> Response {
    match FONTS
        .contains(&file.as_str())
        .then(|| fs::read(app.shared.pages.join("fonts").join(&file)))
    {
        Some(Ok(bytes)) => ([(header::CONTENT_TYPE, "font/woff2")], bytes).into_response(),
        _ => not_yet().await,
    }
}

async fn later(State(app): State<App>, Query(query): Query<HashMap<String, String>>) -> Response {
    let name = query.get("name").map_or("", String::as_str);
    match page::later(&app.shared.pages, name) {
        Some(parts) => Json(parts).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({"ok": false, "message": "no such part"})),
        )
            .into_response(),
    }
}

async fn events(
    State(app): State<App>,
    Query(ask): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    // the app marks its own stream with `app=1`; the phone's listener has no app
    let hold =
        (ask.get("app").is_some_and(|v| v == "1") && !app.lan).then(|| app.shared.app.hold());
    stream::serve(&app.shared.hub, app.stop.clone(), hold)
}

/// POST /api/ui {"theme": "cosmic"}: the keys given, kept with the others.
async fn save_look(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let given: Vec<(&str, &str)> = LOOK
        .iter()
        .filter_map(|(key, _)| Some((*key, request[*key].as_str()?)))
        .collect();
    let wrong: Vec<&str> = LOOK
        .iter()
        .filter(|(key, fits)| !request[*key].is_null() && !request[*key].as_str().is_some_and(fits))
        .map(|(key, _)| *key)
        .collect();
    if given.is_empty() || !wrong.is_empty() {
        let said = if wrong.is_empty() {
            "nothing given".to_string()
        } else {
            wrong.join(", ")
        };
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "message": format!("not kept: {said}")})),
        )
            .into_response();
    }
    let mut ui = look(&app.shared);
    for (key, value) in given {
        ui[key] = json!(value);
    }
    let kept = app
        .shared
        .with_db(|db| keep::serve_put(db, "ui", &ui.to_string()));
    if let Err(why) = kept {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "message": format!("not kept: {}", why.line)})),
        )
            .into_response();
    }
    let _ = app.shared.hub.send(r#"{"kind":"ui"}"#.into());
    Json(json!({"ok": true, "ui": ui})).into_response()
}

async fn phone(State(app): State<App>) -> Json<Value> {
    Json(app.shared.phone.answer(&app.shared))
}

async fn phone_switch(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let (code, answer) = app.shared.phone.switch(&app.shared, router, &request).await;
    (
        StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
        Json(answer),
    )
        .into_response()
}

async fn quit(State(app): State<App>) -> Json<Value> {
    let _ = app.shared.quit.send(true);
    Json(json!({"ok": true}))
}

pub async fn not_yet() -> Response {
    let said =
        json!({"error": "not found", "message": "This address is not built into this prw yet."});
    (StatusCode::NOT_FOUND, Json(said)).into_response()
}
