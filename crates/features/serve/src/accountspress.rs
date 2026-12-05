use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::programs::HostPrograms;
use prw_firstrun::login::DeviceLogin;
use prw_settings::accounts::Accounts;
use prw_settings::apply::Apply;
use prw_settings::jiralogin::JiraLogin;
use prw_settings::sectionview::SectionView;
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::app::App;

pub struct AccountRoutes;

impl AccountRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/settings", get(Self::settings))
            .route("/api/settings/fields", get(Self::fields))
            .route("/api/settings/set", post(Self::set))
            .route("/api/settings/github/sign-in", post(Self::sign_in))
            .route("/api/settings/github/access", post(Self::access))
            .route("/api/settings/jira/test", post(Self::jira_test))
            .route("/api/settings/jira/login", post(Self::jira_login))
    }

    async fn settings(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                let sign_in = shared
                    .sign_in
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                    .filter(|login| login.host() == host)
                    .map(DeviceLogin::state);
                let git = GitCli::find().ok();
                let github = Github::find().map_err(|why| why.to_string());
                (
                    200,
                    Accounts::of(
                        &shared.state_dir,
                        git.as_ref().map(|git| git as &dyn Git),
                        github
                            .as_ref()
                            .map(|gh| gh as &dyn Account)
                            .map_err(String::as_str),
                    )
                    .answer(sign_in.as_ref()),
                )
            })
            .await
    }

    async fn fields(app: State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
        let find = ask.get("find").cloned().unwrap_or_default();
        app.0
            .work(move |shared| {
                let jira = Jira::signed_in(&shared.state_dir);
                let names = if jira {
                    shared.with_db(|conn| prw_tickets::Statuses::kept_names(conn))
                } else {
                    Vec::new()
                };
                (
                    200,
                    SectionView::of(&shared.state_dir).answer_found(jira, &names, &find),
                )
            })
            .await
    }

    async fn set(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let key = request["key"].as_str().unwrap_or_default();
                let done =
                    Apply::of(&shared.state_dir).set(key, &request["value"], "window: settings");
                if done["ok"] == json!(true) {
                    (200, json!({"ok": true, "message": "Saved."}))
                } else {
                    let message = done["errors"][key]
                        .as_str()
                        .or_else(|| {
                            done["errors"]
                                .as_object()
                                .and_then(|errors| errors.values().next())
                                .and_then(Value::as_str)
                        })
                        .unwrap_or("not saved");
                    (
                        400,
                        json!({"ok": false, "message": message, "errors": done["errors"]}),
                    )
                }
            })
            .await
    }

    async fn sign_in(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                let mut slot = shared
                    .sign_in
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(running) = slot.as_ref().filter(|login| login.host() == host) {
                    let state = running.state();
                    if state["done"] != json!(true) {
                        return (200, json!({"ok": true, "signIn": state}));
                    }
                }
                match DeviceLogin::start(&HostPrograms, &host) {
                    Ok(login) => {
                        let state = login.state();
                        *slot = Some(login);
                        (200, json!({"ok": true, "signIn": state}))
                    }
                    Err(why) => (502, json!({"ok": false, "message": why.to_string()})),
                }
            })
            .await
    }

    async fn access(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let git = GitCli::find().ok();
                let github = Github::find().map_err(|why| why.to_string());
                (
                    200,
                    Accounts::of(
                        &shared.state_dir,
                        git.as_ref().map(|git| git as &dyn Git),
                        github
                            .as_ref()
                            .map(|gh| gh as &dyn Account)
                            .map_err(String::as_str),
                    )
                    .access(),
                )
            })
            .await
    }

    async fn jira_test(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let site = request["site"].as_str().unwrap_or_default();
                let email = request["email"].as_str().unwrap_or_default();
                let token = request["token"].as_str().unwrap_or_default();
                let (ok, message) = JiraLogin::test(&shared.state_dir, site, email, token);
                (
                    if ok { 200 } else { 400 },
                    json!({"ok": ok, "message": message}),
                )
            })
            .await
    }

    async fn jira_login(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |_| {
                let email = request["email"].as_str().unwrap_or_default();
                let token = request["token"].as_str().unwrap_or_default();
                let (ok, message) = JiraLogin::save(email, token);
                (
                    if ok { 200 } else { 400 },
                    json!({"ok": ok, "message": message}),
                )
            })
            .await
    }
}
