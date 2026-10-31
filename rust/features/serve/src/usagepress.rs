//! The Usage tab of Settings: `GET /api/usage`, your plan's numbers (only with the read on) and PR Watch's share of
//! them (what it says is in prw-usage); and `POST /api/usage/mine`, Open in my session on a pass a limit holds.
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::{clock, paths, settings, store};
use prw_sessions::mine;
use serde_json::{json, Value};

use crate::app::{App, Shared};
use crate::tickets::work;

const NO_FOLDER: &str = "no folder of yours for {repo}: none at ~/Workspace/{name}, and none set with the repo's ⋯ in Settings › Repos & rules";
const FOLDER_GONE: &str = "your folder of {repo}, {folder}, is gone: set another with the repo's ⋯ in Settings › Repos & rules";

async fn usage(State(app): State<App>) -> Json<Value> {
    let dir = app.shared.state_dir.clone();
    let answer = tokio::task::spawn_blocking(move || {
        let mut conn = store::open(&paths::db(&dir)).map_err(|why| why.to_string())?;
        let passes = prw_sessions::usage::passes(&conn).map_err(|why| why.line)?;
        prw_usage::answer::answer(&mut conn, &dir, clock::now(), &passes).map_err(|why| why.line)
    })
    .await;
    Json(match answer {
        Ok(Ok(found)) => found,
        Ok(Err(why)) => json!({"ok": false, "message": why}),
        Err(_) => json!({"ok": false, "message": "the usage read did not finish"}),
    })
}

/// `POST /api/usage/mine {"key": "web#77"}`: your own session on the PR, in your folder of the repo, started with the
/// line the held pass would run. Only a PR a limit holds; its pass stays in line until you stop it there.
fn open_mine(shared: &Shared, request: &Value) -> (u16, Value) {
    let refuse = |code: u16, message: String| (code, json!({"ok": false, "message": message}));
    let key = request["key"].as_str().unwrap_or_default();
    let (name, number) = key.split_once('#').unwrap_or((key, ""));
    if name.is_empty() || number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return refuse(400, "no PR named".into());
    }
    let prompt = shared
        .reader()
        .ok()
        .and_then(|conn| prw_reviews::held_prompt(&conn, key));
    let Some(prompt) = prompt else {
        return refuse(409, format!("{name} #{number}: no limit holds it now"));
    };
    let Some(repo) = settings::watched(&shared.state_dir)
        .into_iter()
        .find(|repo| repo.name == name)
    else {
        return refuse(409, format!("{name} is no repo PR Watch watches"));
    };
    let Some(folder) = repo.your_folder() else {
        let said = if repo.folder.is_empty() {
            NO_FOLDER
        } else {
            FOLDER_GONE
        };
        let said = said
            .replace("{repo}", name)
            .replace("{name}", repo.repo.rsplit('/').next().unwrap_or(name))
            .replace("{folder}", &repo.folder);
        return refuse(409, said);
    };
    match mine::open(&shared.state_dir, name, number, &folder, &prompt) {
        Ok(_) => (
            200,
            json!({"ok": true, "message": format!("Your session on {name} #{number} is open")}),
        ),
        Err(why) => refuse(409, why),
    }
}

pub fn routes() -> Router<App> {
    Router::new().route("/api/usage", get(usage)).route(
        "/api/usage/mine",
        post(|app: State<App>, Json(request): Json<Value>| {
            work(app, move |shared| open_mine(shared, &request))
        }),
    )
}
