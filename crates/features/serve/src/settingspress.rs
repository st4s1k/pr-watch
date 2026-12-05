use prw_core::config::Settings;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::account::Account;
use prw_core::action::SettingsButton;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::statedir::StateDir;
use prw_settings::actions;
use prw_settings::apply::Apply;
use prw_settings::file::ConfigFile;
use prw_settings::permissions::Permissions;
use prw_settings::presets::Presets;
use prw_settings::refcommits::RefCommits;
use prw_settings::refs::RefRepos;
use prw_settings::rows::Rows;
use prw_settings::undo::Undo;
use serde_json::{json, Value};

use crate::app::App;

type Change = fn(&StateDir, &Value) -> Value;

const CHANGES: [(&str, Change); 2] = [
    ("/api/presets/save", |dir, request| {
        Presets::of(dir).save(&Settings::of(dir).github_host(), request)
    }),
    ("/api/presets/delete", |dir, request| {
        Presets::of(dir).delete(request)
    }),
];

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

    async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        tokio::task::spawn_blocking(work).await.ok()
    }

    fn state(app: &App) -> StateDir {
        app.shared.state_dir.clone()
    }

    fn config(State(app): State<App>) -> Json<Value> {
        let git = GitCli::find().ok();
        Json(ConfigFile::of(&app.shared.state_dir).answer(git.as_ref().map(|git| git as &dyn Git)))
    }

    async fn save(State(app): State<App>, Json(request): Json<Value>) -> Response {
        let (dir, lan) = (Self::state(&app), app.lan);
        let form = if request["config"].is_object() {
            request["config"].clone()
        } else {
            json!({})
        };
        let check = request["check"] == json!(true);
        let result = Self::blocking(move || {
            let git = GitCli::find().ok();
            let github = Github::find().map_err(|why| why.to_string());
            Apply::of(&dir).apply(
                &form,
                check,
                lan,
                None,
                git.as_ref().map(|git| git as &dyn Git),
                github
                    .as_ref()
                    .map(|gh| gh as &dyn Account)
                    .map_err(String::as_str),
            )
        })
        .await;
        Self::ok_or(
            result.unwrap_or_else(
                || json!({"ok": false, "errors": {"_": "the save did not finish"}}),
            ),
            400,
        )
    }

    fn undo_preview(State(app): State<App>) -> Json<Value> {
        let git = GitCli::find().ok();
        Json(Undo::of(&app.shared.state_dir).preview(git.as_ref().map(|git| git as &dyn Git)))
    }

    async fn rollback(State(app): State<App>, Json(request): Json<Value>) -> Response {
        let dir = Self::state(&app);
        let result = Self::blocking(move || {
            let git = GitCli::find().ok();
            let github = Github::find().map_err(|why| why.to_string());
            Undo::of(&dir).rollback(
                &request,
                git.as_ref().map(|git| git as &dyn Git),
                github
                    .as_ref()
                    .map(|gh| gh as &dyn Account)
                    .map_err(String::as_str),
            )
        })
        .await;
        Self::ok_or(
            result
                .unwrap_or_else(|| json!({"ok": false, "message": "the rollback did not finish"})),
            400,
        )
    }

    fn rules_check(Json(request): Json<Value>) -> Response {
        let (code, body) = Rows::check(&request);
        Self::reply(code, body)
    }

    fn presets_list(State(app): State<App>) -> Json<Value> {
        Json(Presets::of(&app.shared.state_dir).answer())
    }

    fn preset_preview(State(app): State<App>, Json(request): Json<Value>) -> Response {
        Self::ok_or(Presets::of(&app.shared.state_dir).preview(&request), 400)
    }

    fn refs_list(State(app): State<App>) -> Json<Value> {
        Json(json!({"repos": RefRepos::of(&app.shared.state_dir).status()}))
    }

    async fn refs_fetch(State(app): State<App>) -> Response {
        let dir = Self::state(&app);
        let result = Self::blocking(move || {
            let git = GitCli::find().ok();
            RefCommits::of(&dir, git.as_ref().map(|git| git as &dyn Git)).fetch_now()
        })
        .await;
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
                            let result = change(&app.shared.state_dir, &request);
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
            .route(
                "/api/config",
                get(|s| async move { Self::config(s) }).post(Self::save),
            )
            .route(
                "/api/config/undo",
                get(|s| async move { Self::undo_preview(s) }),
            )
            .route("/api/config/rollback", post(Self::rollback))
            .route(
                "/api/rules/check",
                post(|j| async move { Self::rules_check(j) }),
            )
            .route(
                "/api/presets",
                get(|s| async move { Self::presets_list(s) }),
            )
            .route(
                "/api/presets/preview",
                post(|s, j| async move { Self::preset_preview(s, j) }),
            )
            .route("/api/refs", get(|s| async move { Self::refs_list(s) }))
            .route("/api/refs/fetch", post(Self::refs_fetch))
            .route("/api/setup/rules", post(Self::add_rules))
            .merge(changes)
    }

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

    fn word(request: &Value) -> &str {
        request["action"].as_str().unwrap_or_default()
    }

    async fn said(app: &App, ok: bool, message: String) -> Response {
        let mut answer = json!({"ok": ok, "message": message});
        crate::cards::CardRoutes::put_state(app, &mut answer).await;
        Self::reply(if ok { 200 } else { 400 }, answer)
    }

    pub async fn button(app: &App, button: SettingsButton<'_>, request: &Value) -> Response {
        let (ok, message) = Self::signed(app, request).button(button);
        Self::said(app, ok, message).await
    }

    pub async fn switch(app: &App, request: &Value) -> Option<Response> {
        let repo = request["repo"].as_str().unwrap_or_default();
        let (ok, message) = Self::signed(app, request).switch(Self::word(request), repo)?;
        Some(Self::said(app, ok, message).await)
    }
}
