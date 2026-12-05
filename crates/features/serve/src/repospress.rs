use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::config::Settings;
use prw_firstrun::repos::Seen;
use prw_settings::actions::Press;
use prw_settings::file::ConfigFile;
use serde_json::{json, Value};

use crate::app::App;

pub struct RepoRoutes;

impl RepoRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/repos/seen", get(Self::seen))
            .route("/api/repos/add", post(Self::add))
    }

    async fn seen(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                let listed = shared
                    .parts
                    .account_or()
                    .map_err(str::to_string)
                    .and_then(|gh| Seen::kept(&host, gh).map_err(|why| why.to_string()));
                match listed {
                    Ok(list) => {
                        let raw = ConfigFile::of(&shared.state_dir).read_or_empty();
                        (200, json!({"ok": true, "repos": Seen::answer(&list, &raw)}))
                    }
                    Err(why) => (502, json!({"ok": false, "message": why})),
                }
            })
            .await
    }

    async fn add(app: State<App>, Json(request): Json<Value>) -> Response {
        app.0
            .work(move |shared| {
                let press = Press {
                    state_dir: &shared.state_dir,
                    by: "window: add repo".into(),
                };
                match press.add_repo(request["repo"].as_str().unwrap_or_default()) {
                    Ok(message) => (200, json!({"ok": true, "message": message})),
                    Err(why) => (400, json!({"ok": false, "message": why.to_string()})),
                }
            })
            .await
    }
}
