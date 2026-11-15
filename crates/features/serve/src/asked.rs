//! What a terminal or export request asks for: the session its fields name.
use axum::http::StatusCode;
use prw_core::prkey::PrKey;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store;
use prw_sessions::launch::Launcher;
use prw_sessions::record::Record;
use serde_json::Value;

use crate::terminal::{refuse, Refused};

/// The JSON body of a request that names a session.
pub(crate) struct Asked<'a>(&'a Value);

impl<'a> Asked<'a> {
    pub(crate) fn of(request: &'a Value) -> Self {
        Self(request)
    }

    /// The session a request names: by its id or its Claude id (`session`), its PR (`repo` and `pr`) or its ticket; the newest.
    pub(crate) fn pick(&self, conn: &store::Connection) -> Result<Record, Refused> {
        let number = match &self.0["pr"] {
            Value::Number(number) => number.as_u64(),
            Value::String(number) => number.parse().ok(),
            _ => None,
        };
        let pr = self.0["repo"]
            .as_str()
            .zip(number)
            .map(|(repo, number)| PrKey::new(repo, number).to_string())
            .unwrap_or_default();
        let ticket = self.0["ticket"].as_str().unwrap_or_default();
        let session = self.0["session"].as_str().unwrap_or_default();
        // a ticket's "Open terminal" of Start in my session names your session, not the ticket's plan or build
        let yours =
            |one: &Record| self.0["mine"] != true || one.kind == prw_core::session::Kind::Mine;
        let all =
            Record::all(conn).map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, &why))?;
        all.into_iter()
            .find(|one| {
                (!session.is_empty() && (one.id == session || one.claude == session))
                    || (session.is_empty() && !pr.is_empty() && one.pr == pr)
                    || (session.is_empty()
                        && pr.is_empty()
                        && !ticket.is_empty()
                        && one.key == ticket
                        && yours(one))
            })
            .ok_or_else(|| {
                refuse(
                    StatusCode::NOT_FOUND,
                    "nothing to reopen: no session was started for it",
                )
            })
    }

    /// The session of the request with a host that answers: a session whose host ended is resumed first.
    pub(crate) fn running(&self, state_dir: &StateDir) -> Result<(Record, bool), Refused> {
        let conn = store::open(&state_dir.db())
            .map_err(|why| refuse(StatusCode::INTERNAL_SERVER_ERROR, &why))?;
        let session = self.pick(&conn)?;
        if session.state != "ended" && Client::new(state_dir).info(&session.host).is_ok() {
            return Ok((session, false));
        }
        Launcher::of(state_dir).resume(&session.id).map_err(|why| {
            refuse(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("The session did not reopen: {why}"),
            )
        })?;
        Ok((session, true))
    }
}
