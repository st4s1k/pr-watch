//! The page's Export, on a session's row, a card's closed session and the terminal panel: `POST /api/terminal/export
//! {"repo", "pr", "session"}`. The session's Claude Code log becomes a Markdown file of its turns in `exports/` of the
//! state folder (prw-activity's sessionlog), shown where it lives when the request comes from the computer itself.
use prw_core::config::Settings;
use std::path::PathBuf;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use prw_activity::sessionlog::SessionLog;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::{clock, open, store};
use prw_sessions::record::Record;
use prw_usage::units;
use serde_json::{json, Value};

use crate::app::App;
use crate::asked::Asked;
use crate::terminal::{refuse, said, Refused};

pub fn routes() -> Router<App> {
    Router::new().route("/api/terminal/export", post(export))
}

/// Where the session worked, in words: `orders #121`, else its ticket, else its id.
fn place(session: &Record) -> String {
    match session.pr.parse::<PrKey>() {
        Ok(pr) => pr.shown(),
        Err(_) if !session.key.is_empty() => session.key.clone(),
        Err(_) => session.id.clone(),
    }
}

/// One export request of a state folder.
struct Export<'a> {
    state_dir: &'a StateDir,
    request: &'a Value,
}

impl<'a> Export<'a> {
    fn of(state_dir: &'a StateDir, request: &'a Value) -> Self {
        Self { state_dir, request }
    }

    /// The export's title and the facts under it: the PR (its address when its repo is watched), the ticket, the session,
    /// when it started and when it was exported.
    fn facts_of(&self, session: &Record, now: i64) -> (String, Vec<(&'static str, String)>) {
        let url = session.pr.parse::<PrKey>().ok().and_then(|pr| {
            let repos = Settings::of(self.state_dir).watched();
            let one = repos.iter().find(|one| one.name == pr.repo())?;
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
            ("Ticket", session.key.clone()),
            ("Session", session.claude.clone()),
            ("Started", clock::stamp(session.since)),
            ("Exported", clock::stamp(now)),
        ];
        (title, facts)
    }

    /// Writes the session's export file.
    fn write(&self, now: i64) -> Result<PathBuf, Refused> {
        let conn = store::open(&self.state_dir.db())
            .map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, &why))?;
        let session = Asked::of(self.request).pick(&conn)?;
        let log = Some(&session.claude)
            .filter(|claude| !claude.is_empty())
            .and_then(|claude| units::log_of(claude))
            .ok_or_else(|| {
                refuse(
                    StatusCode::NOT_FOUND,
                    format!(
                        "{}: nothing to export: Claude Code no longer has its session",
                        place(&session)
                    ),
                )
            })?;
        let (title, facts) = self.facts_of(&session, now);
        SessionLog {
            name: &session.id,
            log: &log,
            title: &title,
            facts: &facts,
        }
        .export(self.state_dir, now)
        .map_err(|why| {
            refuse(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("The export failed: {why}"),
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
            let shown = if !app.lan && open::reveal(&file).is_ok() {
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
