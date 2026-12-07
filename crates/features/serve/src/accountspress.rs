use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::cli::providers::Providers;
use prw_core::config::Settings;
use prw_firstrun::login::{CliLogin, Target};
use prw_settings::accounts::Accounts;
use prw_settings::apply::Apply;
use prw_settings::jiralogin::JiraLogin;
use prw_settings::sectionview::SectionView;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

use crate::app::{App, Shared};

pub struct AccountRoutes;

impl AccountRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/settings", get(Self::settings))
            .route("/api/settings/fields", get(Self::fields))
            .route("/api/settings/set", post(Self::set))
            .route("/api/settings/github/sign-in", post(Self::sign_in))
            .route("/api/settings/sign-in", post(Self::sign_in_target))
            .route("/api/settings/sign-in/code", post(Self::sign_in_code))
            .route("/api/settings/sign-in/cancel", post(Self::sign_in_cancel))
            .route("/api/settings/github/access", post(Self::access))
            .route("/api/settings/jira/test", post(Self::jira_test))
            .route("/api/settings/jira/login", post(Self::jira_login))
    }

    async fn settings(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let sign_ins: BTreeMap<String, Value> = {
                    let mut map = shared
                        .sign_in
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let mut finished = Vec::new();
                    let mut clear_claude_cache = false;
                    let mut out = BTreeMap::new();
                    for (key, login) in map.iter() {
                        let state = login.state();
                        if state["cancelled"] == json!(true) {
                            continue;
                        }
                        if state["done"] == json!(true) && state["ok"] == json!(true) {
                            if !matches!(login.target(), Target::Gh(_)) {
                                clear_claude_cache = true;
                            }
                            finished.push(key.clone());
                            continue;
                        }
                        out.insert(key.clone(), state);
                    }
                    if clear_claude_cache {
                        Providers::clear_cache();
                    }
                    for key in finished {
                        map.remove(&key);
                    }
                    out
                };
                (
                    200,
                    Accounts::of(
                        &shared.state_dir,
                        shared.parts.git(),
                        shared.parts.account_or(),
                        shared.parts.board(),
                    )
                    .answer(&sign_ins),
                )
            })
            .await
    }

    async fn fields(app: State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
        let find = ask.get("find").cloned().unwrap_or_default();
        app.0
            .work(move |shared| {
                let jira = shared.parts.board().signed_in();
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

    fn start_target(shared: &Shared, target: Target) -> (u16, Value) {
        let key = target.key();
        let mut slot = shared
            .sign_in
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(running) = slot.get(&key) {
            let state = running.state();
            if state["done"] != json!(true) {
                return (200, json!({"ok": true, "signIn": state}));
            }
        }
        match CliLogin::start(shared.parts.programs(), target) {
            Ok(login) => {
                let state = login.state();
                slot.insert(key, login);
                (200, json!({"ok": true, "signIn": state}))
            }
            Err(why) => (502, json!({"ok": false, "message": why.to_string()})),
        }
    }

    async fn sign_in(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                Self::start_target(shared, Target::Gh(host))
            })
            .await
    }

    async fn sign_in_target(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                let raw = request["target"].as_str().unwrap_or_default();
                let Some(target) = Target::parse(raw, &host) else {
                    return (
                        400,
                        json!({"ok": false, "message": "unknown sign-in target"}),
                    );
                };
                Self::start_target(shared, target)
            })
            .await
    }

    async fn sign_in_code(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                let raw = request["target"].as_str().unwrap_or_default();
                let Some(target) = Target::parse(raw, &host) else {
                    return (
                        400,
                        json!({"ok": false, "message": "unknown sign-in target"}),
                    );
                };
                let key = target.key();
                let slot = shared
                    .sign_in
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let Some(login) = slot.get(&key) else {
                    return (
                        400,
                        json!({"ok": false, "message": format!("no sign-in is running for {key}")}),
                    );
                };
                let sent = if request["enter"] == json!(true) {
                    login.send_enter()
                } else {
                    login.send_code(request["code"].as_str().unwrap_or_default())
                };
                match sent {
                    Ok(()) => (200, json!({"ok": true, "signIn": login.state()})),
                    Err(why) => (400, json!({"ok": false, "message": why.to_string()})),
                }
            })
            .await
    }

    async fn sign_in_cancel(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                let raw = request["target"].as_str().unwrap_or_default();
                let Some(target) = Target::parse(raw, &host) else {
                    return (
                        400,
                        json!({"ok": false, "message": "unknown sign-in target"}),
                    );
                };
                let key = target.key();
                let mut slot = shared
                    .sign_in
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(login) = slot.remove(&key) {
                    login.cancel();
                }
                (200, json!({"ok": true, "message": "Cancelled."}))
            })
            .await
    }

    async fn access(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                (
                    200,
                    Accounts::of(
                        &shared.state_dir,
                        shared.parts.git(),
                        shared.parts.account_or(),
                        shared.parts.board(),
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
                let (ok, message) =
                    JiraLogin::test(&shared.state_dir, shared.parts.board(), site, email, token);
                (
                    if ok { 200 } else { 400 },
                    json!({"ok": ok, "message": message}),
                )
            })
            .await
    }

    async fn jira_login(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let email = request["email"].as_str().unwrap_or_default();
                let token = request["token"].as_str().unwrap_or_default();
                let (ok, message) = JiraLogin::save(shared.parts.board(), email, token);
                (
                    if ok { 200 } else { 400 },
                    json!({"ok": ok, "message": message}),
                )
            })
            .await
    }
}
