use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_core::claudecli::ClaudeCli;
use prw_core::config::Settings;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::notify::HostNotifier;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::statedir::StateDir;
use prw_fix::press::{Press, Said};
use prw_fix::Fixes;
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::app::App;

pub struct FixPress;

impl FixPress {
    pub fn routes() -> Router<App> {
        Router::new()
            .route(
                "/api/teamcomments/post",
                post(
                    |State(app): State<App>, Json(request): Json<Value>| async move {
                        let (pr, id) = (PrKey::pressed(&request), Self::text(&request, "id"));
                        Self::run(&app, |ctx, dir| {
                            let git = GitCli::find().map_err(|why| why.to_string());
                            let github = Github::find().map_err(|why| why.to_string());
                            let host = SessionHost::new(dir);
                            let jira = Jira::open(dir).ok();
                            let fixes = git.as_ref().map_err(String::as_str).and_then(|git| {
                                github.as_ref().map_err(String::as_str).map(|gh| Fixes {
                                    state_dir: dir,
                                    git,
                                    reads: gh,
                                    writes: gh,
                                    branches: gh,
                                    sessions: &host,
                                    programs: &HostPrograms,
                                    claude: &ClaudeCli,
                                    notifier: &HostNotifier,
                                    jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
                                })
                            });
                            Press::post(ctx, dir, fixes, &pr, id)
                        })
                    },
                ),
            )
            .route(
                "/api/teamcomments/mark",
                post(
                    |State(app): State<App>, Json(request): Json<Value>| async move {
                        let (pr, id) = (PrKey::pressed(&request), Self::text(&request, "id"));
                        Self::run(&app, |ctx, dir| {
                            Press::mark(ctx, dir, &pr, id, Self::text(&request, "mark"))
                        })
                    },
                ),
            )
    }

    fn text<'a>(request: &'a Value, field: &str) -> &'a str {
        request[field].as_str().unwrap_or_default()
    }

    fn run(app: &App, press: impl FnOnce(&mut Ctx, &StateDir) -> Said) -> Response {
        let shared = &app.shared;
        let (ok, message) = shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            press(&mut ctx, &shared.state_dir)
        });
        let code = if ok {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        (code, Json(json!({"ok": ok, "message": message}))).into_response()
    }
}
