//! The Usage tab of Settings: `GET /api/usage`, your plan's numbers (only with the read on) and PR Watch's share of
//! them (what it says is in prw-usage); and `POST /api/usage/mine`, Open in my session on a pass a limit holds.
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::{clock, store};
use prw_sessions::mine::Mine;
use serde_json::{json, Value};

use crate::app::{App, Shared};

/// The addresses of the Usage tab.
pub struct UsagePress;

impl UsagePress {
    async fn usage(State(app): State<App>) -> Json<Value> {
        let dir = app.shared.state_dir.clone();
        let answer = tokio::task::spawn_blocking(move || {
            let mut conn = store::open(&dir.db()).map_err(|why| why.to_string())?;
            let passes =
                prw_sessions::usage::SessionUsage::passes(&conn).map_err(|why| why.line)?;
            prw_usage::answer::Answer::new(&mut conn, &dir, clock::now(), &passes)
                .json()
                .map_err(|why| why.line)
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
        let Some(pr) = key.parse::<PrKey>().ok().filter(|pr| !pr.repo().is_empty()) else {
            return refuse(400, "no PR named".into());
        };
        let name = pr.repo();
        let prompt = shared
            .reader()
            .ok()
            .and_then(|conn| prw_reviews::View::held_prompt(&conn, key));
        let Some(prompt) = prompt else {
            return refuse(409, format!("{}: no limit holds it now", pr.shown()));
        };
        let Some(repo) = Settings::of(&shared.state_dir)
            .watched()
            .into_iter()
            .find(|repo| repo.name == name)
        else {
            return refuse(409, format!("{name} is no repo PR Watch watches"));
        };
        let folder = match repo.your_folder_or_why() {
            Ok(folder) => folder,
            Err(why) => return refuse(409, why.to_string()),
        };
        match Mine::of(&shared.state_dir, &folder, &prompt).open(&pr) {
            Ok(_) => (
                200,
                json!({"ok": true, "message": format!("Your session on {} is open", pr.shown())}),
            ),
            Err(why) => refuse(409, why.into()),
        }
    }

    pub fn routes() -> Router<App> {
        Router::new().route("/api/usage", get(Self::usage)).route(
            "/api/usage/mine",
            post(|app: State<App>, Json(request): Json<Value>| {
                app.0.work(move |shared| Self::open_mine(shared, &request))
            }),
        )
    }
}
