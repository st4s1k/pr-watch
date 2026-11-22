//! The window's Add repo: `GET /api/repos/seen` (the repos you can see on your GitHub host, each marked watched or not) and
//! `POST /api/repos/add` (watch one with the defaults). What each does is in prw-firstrun and prw-settings. The guard
//! keeps both on the computer itself: the list names private repos and the press writes config.json.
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

/// The addresses of Add repo.
pub struct RepoRoutes;

impl RepoRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/repos/seen", get(Self::seen))
            .route("/api/repos/add", post(Self::add))
    }

    /// `{"ok": true, "repos": [{repo, private, watched}]}`, or `{"ok": false, "message"}` and a 502 when gh did not answer.
    async fn seen(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let host = Settings::of(&shared.state_dir).github_host();
                match Seen::kept(&host) {
                    Ok(list) => {
                        let raw = ConfigFile::of(&shared.state_dir).read_or_empty();
                        (200, json!({"ok": true, "repos": Seen::answer(&list, &raw)}))
                    }
                    Err(why) => (502, json!({"ok": false, "message": why.to_string()})),
                }
            })
            .await
    }

    /// `{"repo": "owner/name"}`: `{"ok": true, "message"}`, or `{"ok": false, "message"}` and a 400 when it is refused.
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
