//! Settings on the page: `/api/config` (as saved, and a save), Undo and its rollback, `/api/rules/check`, the team
//! presets, the reference repos and "Add them for me". The page's buttons of Settings that go through `/api/action` are
//! `settings_action`. What each does is in prw-settings; a save from the phone may not change a risky key.
use std::path::{Path, PathBuf};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_settings::{
    actions, apply, permissions, presetapply, presets, read, refs, rulecheck, undo,
};
use serde_json::{json, Value};

use crate::app::App;

fn reply(code: u16, body: Value) -> Response {
    (
        StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
        Json(body),
    )
        .into_response()
}

fn ok_or(body: Value, other: u16) -> Response {
    reply(
        if body["ok"] == json!(true) {
            200
        } else {
            other
        },
        body,
    )
}

/// `presets/default-presets.json` of the install, beside the page's folder.
fn built_in(app: &App) -> PathBuf {
    app.shared
        .pages
        .parent()
        .map_or_else(
            || PathBuf::from("presets"),
            |install| install.join("presets"),
        )
        .join("default-presets.json")
}

/// Work that asks gh or git runs off the server's own threads.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

fn state(app: &App) -> PathBuf {
    app.shared.state_dir.clone()
}

async fn config(State(app): State<App>) -> Json<Value> {
    Json(read::answer(&app.shared.state_dir))
}

async fn save(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let (dir, lan) = (state(&app), app.lan);
    let form = if request["config"].is_object() {
        request["config"].clone()
    } else {
        json!({})
    };
    let check = request["check"] == json!(true);
    let result = blocking(move || apply::apply(&dir, &form, check, lan, None)).await;
    ok_or(
        result.unwrap_or_else(|| json!({"ok": false, "errors": {"_": "the save did not finish"}})),
        400,
    )
}

async fn undo_preview(State(app): State<App>) -> Json<Value> {
    Json(undo::preview(&app.shared.state_dir))
}

async fn rollback(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let dir = state(&app);
    let result = blocking(move || undo::rollback(&dir, &request)).await;
    ok_or(
        result.unwrap_or_else(|| json!({"ok": false, "message": "the rollback did not finish"})),
        400,
    )
}

async fn rules_check(Json(request): Json<Value>) -> Response {
    let (code, body) = rulecheck::check(&request);
    reply(code, body)
}

fn github_host(dir: &Path) -> String {
    prw_core::settings::setting(dir, "github_host")
        .as_str()
        .filter(|host| !host.is_empty())
        .unwrap_or("github.com")
        .to_string()
}

async fn presets_list(State(app): State<App>) -> Json<Value> {
    Json(presets::answer(&app.shared.state_dir, &built_in(&app)))
}

async fn preset_preview(State(app): State<App>, Json(request): Json<Value>) -> Response {
    ok_or(
        presetapply::preview(&app.shared.state_dir, &built_in(&app), &request),
        400,
    )
}

type Change = fn(&Path, &Path, &Value) -> Value;

const CHANGES: [(&str, Change); 3] = [
    ("/api/presets/save", |dir, built, request| {
        presets::save(dir, built, &github_host(dir), request)
    }),
    ("/api/presets/delete", |dir, built, request| {
        presets::delete(dir, built, request)
    }),
    ("/api/presets/restore", |dir, built, _| {
        presets::restore(dir, built)
    }),
];

async fn refs_list(State(app): State<App>) -> Json<Value> {
    Json(json!({"repos": refs::status(&app.shared.state_dir)}))
}

async fn refs_fetch(State(app): State<App>) -> Response {
    let dir = state(&app);
    let result = blocking(move || refs::fetch_now(&dir)).await;
    ok_or(
        result.unwrap_or_else(|| json!({"ok": false, "message": "the fetch did not finish"})),
        500,
    )
}

async fn add_rules(State(app): State<App>) -> Response {
    let dir = state(&app);
    let result = blocking(move || permissions::add(&dir)).await;
    ok_or(
        result.unwrap_or_else(|| json!({"ok": false, "message": "not added"})),
        500,
    )
}

pub fn routes() -> Router<App> {
    let changes = CHANGES
        .iter()
        .fold(Router::new(), |router, (path, change)| {
            let change = *change;
            router.route(
                path,
                post(
                    move |State(app): State<App>, Json(request): Json<Value>| async move {
                        let result = change(&app.shared.state_dir, &built_in(&app), &request);
                        ok_or(
                            result.clone(),
                            if result["conflict"].is_string() {
                                409
                            } else {
                                400
                            },
                        )
                    },
                ),
            )
        });
    Router::new()
        .route("/api/config", get(config).post(save))
        .route("/api/config/undo", get(undo_preview))
        .route("/api/config/rollback", post(rollback))
        .route("/api/rules/check", post(rules_check))
        .route("/api/presets", get(presets_list))
        .route("/api/presets/preview", post(preset_preview))
        .route("/api/refs", get(refs_list))
        .route("/api/refs/fetch", post(refs_fetch))
        .route("/api/setup/rules", post(add_rules))
        .merge(changes)
}

/// The words of POST /api/action that change Settings: None when `word` is not one of them.
pub async fn settings_action(app: &App, word: &str, request: &Value) -> Option<Response> {
    let mut request = request.clone();
    let by = format!(
        "{}: {word}",
        if app.lan {
            "phone"
        } else if request["panel"] == json!(true) {
            "panel"
        } else {
            "dashboard"
        }
    );
    request["by"] = json!(by);
    let (ok, message) = actions::run(&app.shared.state_dir, word, &request)?;
    let mut answer = json!({"ok": ok, "message": message});
    crate::cards::put_state(app, &mut answer).await;
    Some(reply(if ok { 200 } else { 400 }, answer))
}
