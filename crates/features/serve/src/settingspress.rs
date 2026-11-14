//! Settings on the page: `/api/config` (as saved, and a save), Undo and its rollback, `/api/rules/check`, the team
//! presets, the reference repos and "Add them for me". The page's buttons of Settings that go through `/api/action` are
//! `button` and `switch`. What each does is in prw-settings; a save from the phone may not change a risky key.
use prw_core::config::Settings;
use std::path::{Path, PathBuf};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::action::SettingsButton;
use prw_core::statedir::StateDir;
use prw_settings::actions;
use prw_settings::apply::Apply;
use prw_settings::file::ConfigFile;
use prw_settings::permissions::Permissions;
use prw_settings::presets::Presets;
use prw_settings::refs::RefRepos;
use prw_settings::rows::Rows;
use prw_settings::undo::Undo;
use serde_json::{json, Value};

use crate::app::App;

type Change = fn(&StateDir, &Path, &Value) -> Value;

const CHANGES: [(&str, Change); 3] = [
    ("/api/presets/save", |dir, built, request| {
        Presets::of(dir, built).save(&Settings::of(dir).github_host(), request)
    }),
    ("/api/presets/delete", |dir, built, request| {
        Presets::of(dir, built).delete(request)
    }),
    ("/api/presets/restore", |dir, built, _| {
        Presets::of(dir, built).restore()
    }),
];

/// The addresses and presses of Settings.
pub struct SettingsPress;

impl SettingsPress {
    fn reply(code: u16, body: Value) -> Response {
        (
            StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
            Json(body),
        )
            .into_response()
    }

    fn ok_or(body: Value, other: u16) -> Response {
        Self::reply(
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

    fn state(app: &App) -> StateDir {
        app.shared.state_dir.clone()
    }

    async fn config(State(app): State<App>) -> Json<Value> {
        Json(ConfigFile::of(&app.shared.state_dir).answer())
    }

    async fn save(State(app): State<App>, Json(request): Json<Value>) -> Response {
        let (dir, lan) = (Self::state(&app), app.lan);
        let form = if request["config"].is_object() {
            request["config"].clone()
        } else {
            json!({})
        };
        let check = request["check"] == json!(true);
        let result = Self::blocking(move || Apply::of(&dir).apply(&form, check, lan, None)).await;
        Self::ok_or(
            result.unwrap_or_else(
                || json!({"ok": false, "errors": {"_": "the save did not finish"}}),
            ),
            400,
        )
    }

    async fn undo_preview(State(app): State<App>) -> Json<Value> {
        Json(Undo::of(&app.shared.state_dir).preview())
    }

    async fn rollback(State(app): State<App>, Json(request): Json<Value>) -> Response {
        let dir = Self::state(&app);
        let result = Self::blocking(move || Undo::of(&dir).rollback(&request)).await;
        Self::ok_or(
            result
                .unwrap_or_else(|| json!({"ok": false, "message": "the rollback did not finish"})),
            400,
        )
    }

    async fn rules_check(Json(request): Json<Value>) -> Response {
        let (code, body) = Rows::check(&request);
        Self::reply(code, body)
    }

    async fn presets_list(State(app): State<App>) -> Json<Value> {
        Json(Presets::of(&app.shared.state_dir, &Self::built_in(&app)).answer())
    }

    async fn preset_preview(State(app): State<App>, Json(request): Json<Value>) -> Response {
        Self::ok_or(
            Presets::of(&app.shared.state_dir, &Self::built_in(&app)).preview(&request),
            400,
        )
    }

    async fn refs_list(State(app): State<App>) -> Json<Value> {
        Json(json!({"repos": RefRepos::of(&app.shared.state_dir).status()}))
    }

    async fn refs_fetch(State(app): State<App>) -> Response {
        let dir = Self::state(&app);
        let result = Self::blocking(move || RefRepos::of(&dir).fetch_now()).await;
        Self::ok_or(
            result.unwrap_or_else(|| json!({"ok": false, "message": "the fetch did not finish"})),
            500,
        )
    }

    async fn add_rules(State(app): State<App>) -> Response {
        let dir = Self::state(&app);
        let result = Self::blocking(move || Permissions::add(&dir)).await;
        Self::ok_or(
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
                            let result =
                                change(&app.shared.state_dir, &Self::built_in(&app), &request);
                            Self::ok_or(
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
            .route("/api/config", get(Self::config).post(Self::save))
            .route("/api/config/undo", get(Self::undo_preview))
            .route("/api/config/rollback", post(Self::rollback))
            .route("/api/rules/check", post(Self::rules_check))
            .route("/api/presets", get(Self::presets_list))
            .route("/api/presets/preview", post(Self::preset_preview))
            .route("/api/refs", get(Self::refs_list))
            .route("/api/refs/fetch", post(Self::refs_fetch))
            .route("/api/setup/rules", post(Self::add_rules))
            .merge(changes)
    }

    /// The press as prw-settings takes it, with who pressed for the settings' history: the phone, the panel or the
    /// dashboard, and the word.
    fn signed<'a>(app: &'a App, request: &Value) -> actions::Press<'a> {
        let place = if app.lan {
            "phone"
        } else if request["panel"] == json!(true) {
            "panel"
        } else {
            "dashboard"
        };
        actions::Press {
            state_dir: &app.shared.state_dir,
            by: format!("{place}: {}", Self::word(request)),
        }
    }

    /// The word of the request's `action`.
    fn word(request: &Value) -> &str {
        request["action"].as_str().unwrap_or_default()
    }

    /// What a press of Settings answers, with the whole state: 400 when it did not do it.
    async fn said(app: &App, ok: bool, message: String) -> Response {
        let mut answer = json!({"ok": ok, "message": message});
        crate::cards::CardRoutes::put_state(app, &mut answer).await;
        Self::reply(if ok { 200 } else { 400 }, answer)
    }

    /// A button of Settings that is no switch (`POST /api/action`).
    pub async fn button(app: &App, button: SettingsButton<'_>, request: &Value) -> Response {
        let (ok, message) = Self::signed(app, request).button(button);
        Self::said(app, ok, message).await
    }

    /// A switch of `POST /api/action`, by the word of the request: None when the word names no switch.
    pub async fn switch(app: &App, request: &Value) -> Option<Response> {
        let repo = request["repo"].as_str().unwrap_or_default();
        let (ok, message) = Self::signed(app, request).switch(Self::word(request), repo)?;
        Some(Self::said(app, ok, message).await)
    }
}
