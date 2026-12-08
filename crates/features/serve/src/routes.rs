use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use prw_store::keep;
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::app::{App, Shared};
use crate::guard::Guard;
use crate::stream::Events;

type Keep = (&'static str, fn(&str) -> bool);

fn theme_id(v: &str) -> bool {
    (1..=24).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase())
}

const LOOK: [Keep; 7] = [
    ("theme", theme_id),
    ("motion", |v| v == "reduce" || v == "full"),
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

pub struct Routes;

impl Routes {
    pub fn router(app: App) -> Router {
        Router::new()
            .route("/api/stream", get(|s, q| async move { Self::events(s, q) }))
            .route(
                "/api/ui",
                get(|s| async move { Self::read_look(s) })
                    .post(|s, j| async move { Self::save_look(s, j) }),
            )
            .route(
                "/api/phone",
                get(|s| async move { Self::phone(s) }).post(Self::phone_switch),
            )
            .route(
                "/api/quit",
                axum::routing::post(|s| async move { Self::quit(s) }),
            )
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
            .fallback(|| async { Self::not_yet() })
            .with_state(app.clone())
            .layer(from_fn_with_state(app, Guard::check))
            .layer(axum::middleware::from_fn(crate::slow::Slow::request))
    }

    pub fn look_on(conn: &prw_store::store::Connection) -> Value {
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

    pub fn look(shared: &Shared) -> Value {
        shared
            .reader()
            .ok()
            .map_or_else(|| json!({}), |conn| Self::look_on(&conn))
    }

    fn events(
        State(app): State<App>,
        Query(ask): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        let hold =
            (ask.get("app").is_some_and(|v| v == "1") && !app.lan).then(|| app.shared.app.hold());
        Events::serve(&app.shared.hub, app.stop.clone(), hold)
    }

    fn read_look(State(app): State<App>) -> Json<Value> {
        Json(json!({"ui": Self::look(&app.shared)}))
    }

    fn save_look(State(app): State<App>, Json(request): Json<Value>) -> Response {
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

    fn phone(State(app): State<App>) -> Json<Value> {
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

    fn quit(State(app): State<App>) -> Json<Value> {
        let _ = app.shared.quit.send(true);
        Json(json!({"ok": true}))
    }

    pub fn not_yet() -> Response {
        let said = json!({"error": "not found", "message": "This address is not built into this prw yet."});
        (StatusCode::NOT_FOUND, Json(said)).into_response()
    }
}
