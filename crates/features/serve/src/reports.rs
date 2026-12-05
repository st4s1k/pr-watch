use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_activity::logs::Ask;
use prw_activity::sheet::Sheet;
use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::clock;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_errors::{Record, Report};
use serde_json::{json, Value};

use crate::app::App;
use crate::error::Read;

type Query_ = Query<HashMap<String, String>>;

const START_HINT: &str = "Press Reload on its line. If it stays, quit PR Watch and open it again.";
const LATE_HINT: &str = "Reload the page. If it comes back, the card that broke needs a fix.";

pub struct Reports;

impl Reports {
    pub fn routes() -> Router<App> {
        Router::new()
            .route("/api/errors", get(|s| async move { Self::errors(s) }))
            .route(
                "/api/errors/acknowledge",
                post(|s, j| async move { Self::acknowledge(s, j) }),
            )
            .route("/api/page-error", post(Self::page_error))
            .route("/api/health", get(Self::health))
            .route(
                "/api/activity",
                get(|s, q| async move { Self::activity(s, q) }),
            )
            .route(
                "/api/logs",
                get(|s, q| async move { Self::logs_sheet(s, q) }),
            )
    }

    fn failed(why: impl std::fmt::Display) -> Response {
        let said = json!({"ok": false, "error": "failed", "message": why.to_string()});
        (StatusCode::INTERNAL_SERVER_ERROR, Json(said)).into_response()
    }

    fn panel(app: &App, message: Option<&str>) -> Response {
        let shared = &app.shared;
        let read = shared
            .reader()
            .and_then(|conn| prw_errors::Record::list(&conn, true).map_err(Read::from));
        match read {
            Err(why) => Self::failed(why),
            Ok(records) => {
                let (open, worst) = prw_errors::Record::summary(&records);
                Json(json!({
                    "ok": true, "message": message, "summary": {"open": open, "worst": worst},
                    "errors": records.iter().map(Record::json).collect::<Vec<_>>(),
                    "path": shared.state_dir.db(),
                }))
                .into_response()
            }
        }
    }

    fn errors(State(app): State<App>) -> Response {
        Self::panel(&app, None)
    }

    fn acknowledge(State(app): State<App>, Json(request): Json<Value>) -> Response {
        let ids: Option<Vec<String>> = request["ids"]
            .as_array()
            .filter(|ids| ids.iter().all(Value::is_string))
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| id.as_str().map(String::from))
                    .collect()
            });
        if request["all"] != true && ids.is_none() {
            let said = json!({"ok": false, "message": "send {\"ids\": [...]} or {\"all\": true}"});
            return (StatusCode::BAD_REQUEST, Json(said)).into_response();
        }
        let done = app.shared.with_db(|db| {
            let wanted = if request["all"] == true {
                None
            } else {
                ids.as_deref()
            };
            prw_errors::Record::acknowledge(db, wanted, clock::now())
        });
        match done {
            Err(why) => Self::failed(why),
            Ok(0) => Self::panel(&app, Some("Nothing to acknowledge")),
            Ok(1) => Self::panel(&app, Some("Acknowledged 1 error")),
            Ok(done) => Self::panel(&app, Some(&format!("Acknowledged {done} errors"))),
        }
    }

    async fn page_error(State(app): State<App>, Json(request): Json<Value>) -> Response {
        let cut = |text: &str, most: usize| {
            text.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(most)
                .collect::<String>()
        };
        let message = cut(request["message"].as_str().unwrap_or("no message"), 300);
        let page = if request["page"] == "panel" {
            "The menu-bar panel"
        } else {
            "The page"
        };
        let late = request["late"] == true;
        let mut report = Report::new(
            "dashboard",
            "error",
            &format!(
                "{page} {}: {message}",
                if late {
                    "hit an error"
                } else {
                    "could not start"
                }
            ),
        );
        report.detail = request["stack"]
            .as_str()
            .map(|stack| stack.chars().take(4000).collect())
            .filter(|s: &String| !s.is_empty());
        report.fix_hint = Some(if late { LATE_HINT } else { START_HINT }.into());
        report.reporter = "the page".into();
        let state_dir = app.shared.state_dir.clone();
        let _ = tokio::task::spawn_blocking(move || report.send(&state_dir)).await;
        Json(json!({"ok": true})).into_response()
    }

    async fn health(State(app): State<App>, Query(ask): Query_) -> Response {
        let (state_dir, registry) = (
            app.shared.state_dir.clone(),
            Arc::clone(&app.shared.registry),
        );
        let fresh = ask.get("fresh").is_some_and(|v| v == "1");
        match tokio::task::spawn_blocking(move || {
            let github = Github::find().map_err(|why| why.to_string());
            let git = GitCli::find().ok();
            let sessions = SessionHost::new(&state_dir);
            prw_health::Health::answer(
                &state_dir,
                &registry,
                github
                    .as_ref()
                    .map(|gh| gh as &dyn Account)
                    .map_err(String::as_str),
                &sessions,
                |dir| {
                    prw_updates::Updates::of(
                        dir,
                        git.as_ref().map(|git| git as &dyn Git),
                        github.as_ref().ok().map(|gh| gh as &dyn Branches),
                        &HostPrograms,
                        &HostNotifier,
                    )
                    .failure()
                },
                fresh,
            )
        })
        .await
        {
            Ok(found) => Json(found).into_response(),
            Err(why) => Self::failed(why),
        }
    }

    fn activity(State(app): State<App>, Query(ask): Query_) -> Json<Value> {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        let now = clock::now();
        let mut sheet = Sheet {
            kind: get("kind"),
            repo: get("repo"),
            page: get("page"),
        }
        .answer(&app.shared.state_dir, now);
        sheet["models"] = Self::models_of_week(&app, now);
        Json(sheet)
    }

    fn models_of_week(app: &App, now: i64) -> Value {
        let passes = app
            .shared
            .reader()
            .ok()
            .and_then(|conn| prw_sessions::usage::SessionUsage::passes(&conn).ok())
            .unwrap_or_default();
        json!(prw_usage::week::Group::lines(
            &passes,
            &prw_usage::units::all_logs(),
            now
        ))
    }

    fn logs_sheet(State(app): State<App>, Query(query): Query_) -> Response {
        let Some(ask) = Ask::of(&query) else {
            let said = json!({"error": "which log? name=events or errors, and after or before as a number"});
            return (StatusCode::BAD_REQUEST, Json(said)).into_response();
        };
        let read = app.shared.reader().and_then(|conn| {
            ask.answer(&app.shared.state_dir, &conn, clock::now())
                .map_err(Read::from)
        });
        read.map_or_else(Self::failed, |found| Json(found).into_response())
    }
}
