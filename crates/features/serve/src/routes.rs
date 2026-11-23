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
use crate::dashboard::Dashboard;
use crate::guard::Guard;
use crate::stream::Events;

const VENDOR: [(&str, &str); 3] = [
    ("xterm.js", "text/javascript; charset=utf-8"),
    ("addon-fit.js", "text/javascript; charset=utf-8"),
    ("xterm.css", "text/css; charset=utf-8"),
];
/// A key of the look and the test of its value.
type Keep = (&'static str, fn(&str) -> bool);

/// The id of a theme: lowercase letters, as `theme.js` and the window's list write them.
fn theme_id(v: &str) -> bool {
    (1..=24).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase())
}

/// The look the pages keep, and the shape of each value.
const LOOK: [Keep; 7] = [
    ("theme", theme_id),
    ("motion", |v| v == "reduce" || v == "full"),
    // the window's themes: dark, light or the system's look, and the theme picked for each side
    ("mode", |v| ["dark", "light", "system"].contains(&v)),
    ("darkTheme", theme_id),
    ("lightTheme", theme_id),
    ("sideWidth", |v| {
        (1..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit())
    }),
    ("whatsNewSeen", |v| {
        (1..=40).contains(&v.len())
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
    }),
];

/// The addresses prw serve answers.
pub struct Routes;

impl Routes {
    /// The routes of one listener, behind the guard.
    pub fn router(app: App) -> Router {
        let pages = prw_pages::Pages {
            templates: app.shared.templates.clone(),
            token: app.shared.token.clone(),
            state_dir: app.shared.state_dir.clone(),
            look_dir: app.shared.pages.clone(),
            setup: crate::firstrun::FirstRun::setup(&app),
        };
        let for_ui_kit = pages.clone();
        Router::new()
            .route("/", get(Self::index))
            .route("/index.html", get(Self::index))
            .route(
                "/panel",
                get(|State(app): State<App>| async move { Self::html(&app, "index.html") }),
            )
            .route(
                "/ui-kit",
                get(move |State(app): State<App>| async move { Self::ui_kit(&app, &for_ui_kit) }),
            )
            .route("/logs", get(Self::logs))
            .route("/vendor/{file}", get(Self::vendor))
            .route("/fonts/{file}", get(Self::font))
            .route("/api/later", get(Self::later))
            .route("/api/stream", get(Self::events))
            .route("/api/ui", get(Self::read_look).post(Self::save_look))
            .route("/api/phone", get(Self::phone).post(Self::phone_switch))
            .route("/api/quit", axum::routing::post(Self::quit))
            .merge(pages.router())
            .merge(crate::accountspress::AccountRoutes::routes())
            .merge(crate::appwatch::routes())
            .merge(crate::action::Buttons::routes())
            .merge(crate::cards::CardRoutes::routes())
            .merge(crate::chatroutes::ChatRoutes::routes())
            .merge(crate::exportpress::routes())
            .merge(crate::fixpress::FixPress::routes())
            .merge(crate::installpress::InstallPress::routes())
            .merge(crate::keyspress::KeyRoutes::routes())
            .merge(crate::mergepress::MergePress::routes())
            .merge(crate::reports::Reports::routes())
            .merge(crate::repospress::RepoRoutes::routes())
            .merge(crate::runs::RunPicker::routes())
            .merge(crate::sessions::SessionRoutes::routes())
            .merge(crate::settingspress::SettingsPress::routes())
            .merge(crate::terminal::routes())
            .merge(crate::toolspress::ToolRoutes::routes())
            .merge(crate::tickets::TicketRoutes::routes())
            .merge(crate::instructroutes::InstructRoutes::routes())
            .merge(crate::updatepress::UpdatePress::routes())
            .merge(crate::welcomepress::WelcomeRoutes::routes())
            .merge(crate::usagepress::UsagePress::routes())
            .fallback(Self::not_yet)
            .with_state(app.clone())
            .layer(from_fn_with_state(app, Guard::check))
    }

    fn title(app: &App) -> String {
        fs::read_to_string(app.shared.state_dir.config())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|config| config["title"].as_str().map(String::from))
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "PR Watch".into())
    }

    /// The saved look as the JSON the page paints in, read on `conn` without taking the writing db lock.
    pub fn look_on(conn: &prw_core::store::Connection) -> Value {
        let kept = keep::Keep::on(conn).serve_get("ui").ok().flatten();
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

    /// The saved look as the JSON the page paints in.
    pub fn look(shared: &Shared) -> Value {
        shared
            .reader()
            .ok()
            .map(|conn| Self::look_on(&conn))
            .unwrap_or_else(|| json!({}))
    }

    fn body(app: &App, name: &str) -> String {
        Dashboard::page(
            &app.shared.pages,
            name,
            &Self::look(&app.shared).to_string(),
            &Self::title(app),
        )
    }

    fn html(app: &App, name: &str) -> Response {
        (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            Self::body(app, name),
        )
            .into_response()
    }

    /// The UI kit: the page, with the template parts drawn by their templates (`</` written `<\/`, so a part's
    /// markup cannot end the script).
    fn ui_kit(app: &App, pages: &prw_pages::Pages) -> Response {
        let parts = prw_pages::ui_kit::drawn(pages).to_string();
        let page = Self::body(app, "ui-kit.html")
            .replace("/*{{TEMPLATE_PARTS}}*/[]", &parts.replace("</", "<\\/"));
        ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], page).into_response()
    }

    async fn index(State(app): State<App>) -> Response {
        if !app.shared.state_dir.config().is_file() {
            return Redirect::to(&format!("/setup?t={}", app.shared.token)).into_response();
        }
        Self::html(&app, "index.html")
    }

    async fn logs(State(app): State<App>) -> Redirect {
        Redirect::to(&format!("/?t={}#logs/events", app.shared.token))
    }

    async fn vendor(State(app): State<App>, Path(file): Path<String>) -> Response {
        let Some((_, kind)) = VENDOR.iter().find(|(name, _)| *name == file) else {
            return Self::not_yet().await;
        };
        match fs::read(app.shared.pages.join("vendor").join(&file)) {
            Ok(bytes) => ([(header::CONTENT_TYPE, *kind)], bytes).into_response(),
            Err(_) => Self::not_yet().await,
        }
    }

    async fn font(State(app): State<App>, Path(file): Path<String>) -> Response {
        match Guard::FONTS
            .contains(&file.as_str())
            .then(|| fs::read(app.shared.pages.join("fonts").join(&file)))
        {
            Some(Ok(bytes)) => ([(header::CONTENT_TYPE, "font/woff2")], bytes).into_response(),
            _ => Self::not_yet().await,
        }
    }

    async fn later(
        State(app): State<App>,
        Query(query): Query<HashMap<String, String>>,
    ) -> Response {
        let name = query.get("name").map_or("", String::as_str);
        match Dashboard::later(&app.shared.pages, name) {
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
        Events::serve(&app.shared.hub, app.stop.clone(), hold)
    }

    /// GET /api/ui: the kept look, as {"ui": {...}}. The window reads its themes from here.
    async fn read_look(State(app): State<App>) -> Json<Value> {
        Json(json!({"ui": Self::look(&app.shared)}))
    }

    /// POST /api/ui {"theme": "cosmic"}: the keys given, kept with the others.
    async fn save_look(State(app): State<App>, Json(request): Json<Value>) -> Response {
        let given: Vec<(&str, &str)> = LOOK
            .iter()
            .filter_map(|(key, _)| Some((*key, request[*key].as_str()?)))
            .collect();
        let wrong: Vec<&str> = LOOK
            .iter()
            .filter(|(key, fits)| {
                !request[*key].is_null() && !request[*key].as_str().is_some_and(fits)
            })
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
        let mut ui = Self::look(&app.shared);
        for (key, value) in given {
            ui[key] = json!(value);
        }
        let kept = app
            .shared
            .with_db(|db| keep::Keep::on(db).serve_put("ui", &ui.to_string()));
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
        let (code, answer) = app
            .shared
            .phone
            .switch(&app.shared, Self::router, &request)
            .await;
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
        let said = json!({"error": "not found", "message": "This address is not built into this prw yet."});
        (StatusCode::NOT_FOUND, Json(said)).into_response()
    }
}
