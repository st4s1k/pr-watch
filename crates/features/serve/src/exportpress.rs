use std::path::{Path, PathBuf};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_activity::sessionlog::SessionLog;
use prw_core::cli::log::SessionLog as CliLog;
use prw_core::config::Settings;
use prw_core::open::Target;
use prw_sessions::record::Record;
use prw_store::store;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::app::App;
use crate::asked::Asked;
use crate::terminal::{refuse, said, Refused};

pub fn routes() -> Router<App> {
    Router::new().route("/api/terminal/export", post(export))
}

fn place(session: &Record) -> String {
    match session.pr.parse::<PrKey>() {
        Ok(pr) => pr.shown(),
        Err(_) if !session.key.is_empty() => session.key.to_string(),
        Err(_) => session.id.to_string(),
    }
}

struct Export<'a> {
    state_dir: &'a StateDir,
    request: &'a Value,
}

impl<'a> Export<'a> {
    fn of(state_dir: &'a StateDir, request: &'a Value) -> Self {
        Self { state_dir, request }
    }

    fn facts_of(&self, session: &Record, now: i64) -> (String, Vec<(&'static str, String)>) {
        let url = session.pr.parse::<PrKey>().ok().and_then(|pr| {
            let repos = Settings::of(self.state_dir).watched();
            let one = repos.iter().find(|one| one.name.as_str() == pr.repo())?;
            Some(one.pr_url(pr.number()))
        });
        let mut kind = session.kind.word().chars();
        let title = format!(
            "{}{} session: {}",
            kind.next()
                .map(|first| first.to_uppercase().to_string())
                .unwrap_or_default(),
            kind.as_str(),
            place(session)
        );
        let facts = vec![
            ("PR", url.unwrap_or_else(|| place(session))),
            ("Ticket", session.key.to_string()),
            (
                "Session",
                session
                    .conversation
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string),
            ),
            ("Started", clock::stamp(session.since)),
            ("Exported", clock::stamp(now)),
        ];
        (title, facts)
    }

    fn write(&self, now: i64) -> Result<PathBuf, Refused> {
        let conn = store::open(&self.state_dir.db())
            .map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, &why))?;
        let session = Asked::of(self.request).pick(&conn)?;
        let log = session
            .conversation
            .as_ref()
            .and_then(|id| CliLog::of(session.cli, Path::new(&session.folder), id))
            .ok_or_else(|| {
                refuse(
                    StatusCode::NOT_FOUND,
                    &format!(
                        "{}: nothing to export: {} no longer has its session",
                        place(&session),
                        session.cli.name()
                    ),
                )
            })?;
        let (title, facts) = self.facts_of(&session, now);
        SessionLog {
            name: session.id.as_str(),
            cli: session.cli,
            log: log.path(),
            title: &title,
            facts: &facts,
        }
        .export(self.state_dir, now)
        .map_err(|why| {
            refuse(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("The export failed: {why}"),
            )
        })
    }
}

async fn export(State(app): State<App>, Json(request): Json<Value>) -> Response {
    let state_dir = app.shared.state_dir.clone();
    let written =
        tokio::task::spawn_blocking(move || Export::of(&state_dir, &request).write(clock::now()))
            .await;
    match written {
        Ok(Ok(file)) => {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            let shown = if !app.lan && Target(&file).reveal().is_ok() {
                ", shown".to_string()
            } else {
                format!(" in {}", file.parent().unwrap_or(&file).display())
            };
            let message = format!("Saved {}{shown}", name.unwrap_or_default());
            Json(json!({"ok": true, "path": file, "message": message})).into_response()
        }
        Ok(Err((code, message))) => said(code, &message),
        Err(why) => said(StatusCode::INTERNAL_SERVER_ERROR, &why.to_string()),
    }
}
