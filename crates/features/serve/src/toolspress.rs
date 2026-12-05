use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::account::Account;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::open;
use prw_install::extras::{Extra, State as Extras};
use prw_install::howto::HowTo;
use prw_settings::permissions::Permissions;
use prw_settings::repostool::ReposTool;
use prw_settings::undo::Undo;
use prw_settings::undoview::UndoView;
use prw_tickets::Instructions;
use serde_json::{json, Value};

use crate::app::{App, Shared};

pub struct ToolRoutes;

impl ToolRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route(
                "/api/settings/repos",
                get(Self::repos).post(Self::repos_press),
            )
            .route("/api/settings/claude", get(Self::claude))
            .route("/api/settings/claude/switch", post(Self::switch))
            .route("/api/settings/claude/how", get(Self::how))
            .route("/api/settings/claude/reveal", post(Self::reveal))
            .route("/api/settings/claude/rules", post(Self::rules))
            .route("/api/settings/undo", get(Self::undo))
    }

    async fn repos(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let git = GitCli::find().ok();
                let github = Github::find().map_err(|why| why.to_string());
                (
                    200,
                    ReposTool::of(
                        &shared.state_dir,
                        git.as_ref().map(|git| git as &dyn Git),
                        github
                            .as_ref()
                            .map(|gh| gh as &dyn Account)
                            .map_err(String::as_str),
                    )
                    .answer(),
                )
            })
            .await
    }

    async fn repos_press(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let git = GitCli::find().ok();
                let github = Github::find().map_err(|why| why.to_string());
                ReposTool::of(
                    &shared.state_dir,
                    git.as_ref().map(|git| git as &dyn Git),
                    github
                        .as_ref()
                        .map(|gh| gh as &dyn Account)
                        .map_err(String::as_str),
                )
                .press(&request)
            })
            .await
    }

    fn claude_view(shared: &Shared) -> Value {
        json!({
            "switches": Extras::listed(&shared.state_dir),
            "rules": Permissions::rules(),
            "instructions": Instructions { state_dir: &shared.state_dir }.listed(),
        })
    }

    async fn claude(app: State<App>) -> Response {
        app.0.work(|shared| (200, Self::claude_view(shared))).await
    }

    async fn switch(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let which = request["which"].as_str().unwrap_or_default();
                let Some(extra) = Extra::parse(which) else {
                    return (400, json!({"ok": false, "message": "Which switch?"}));
                };
                let on = request["on"] == json!(true);
                let (ok, message) = match extra.set(&shared.state_dir, on) {
                    Ok(lines) => (true, lines.join(" · ")),
                    Err(why) => (false, why.to_string()),
                };
                (
                    if ok { 200 } else { 400 },
                    json!({"ok": ok, "message": message, "view": Self::claude_view(shared)}),
                )
            })
            .await
    }

    async fn how(app: State<App>, Query(ask): Query<HashMap<String, String>>) -> Response {
        app.0
            .work(move |shared| {
                let name = ask.get("name").cloned().unwrap_or_default();
                match HowTo::new(&shared.state_dir, &name).sections() {
                    Some(found) => (200, found.view(&name)),
                    None => (
                        404,
                        json!({"ok": false, "message": "No text found for that skill."}),
                    ),
                }
            })
            .await
    }

    async fn reveal(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let text = |key: &str| request[key].as_str().unwrap_or_default().to_string();
                let (name, file) = (text("name"), text("file"));
                let done = HowTo::new(&shared.state_dir, &name)
                    .file_for(&file)
                    .map_err(|why| why.to_string())
                    .and_then(|path| open::reveal(&path).map_err(|why| why.to_string()));
                match done {
                    Ok(()) => (
                        200,
                        json!({"ok": true, "message": format!("{file} shown.")}),
                    ),
                    Err(why) => (400, json!({"ok": false, "message": why})),
                }
            })
            .await
    }

    async fn rules(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let done = Permissions::add(&shared.state_dir);
                let ok = done["ok"] == json!(true);
                (
                    if ok { 200 } else { 500 },
                    json!({"ok": ok, "message": Permissions::said(&done)}),
                )
            })
            .await
    }

    async fn undo(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let git = GitCli::find().ok();
                (
                    200,
                    UndoView::view(
                        &Undo::of(&shared.state_dir)
                            .preview(git.as_ref().map(|git| git as &dyn Git)),
                    ),
                )
            })
            .await
    }
}
