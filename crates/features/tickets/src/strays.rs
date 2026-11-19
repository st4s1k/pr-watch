//! A fix session of PR Watch that no record knows (a start that lost its record, or one the app never saw) ends once
//! its work is over: its ticket is Done in Jira's kept read, its PR is merged or closed, and it has run an hour with
//! nobody's terminal open. Its host is closed and one line says so. A session that has a record is `End::reap`'s.

use prw_core::prkey::PrKey;
use prw_core::session::client::Client;
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, door};
use prw_sessions::record::Record;

use crate::read;

/// Run this long with no terminal open: nobody is coming back to it.
const IDLE: i64 = 3600;
/// The job of the sessions this ends.
const FIX: &str = "fix";

/// The key of the PR a fix session `id` works on: `<ticket>-<repo>-<number>-fix` gives `<repo>#<number>`. A session no
/// record knows has nothing but its name to say it.
fn pr_of(id: &str, ticket: &str, number: &str) -> Option<String> {
    let repo = id
        .strip_prefix(&format!("{ticket}-"))?
        .strip_suffix(&format!("-{number}-{FIX}"))?;
    Some(PrKey::new(repo, number.parse().ok()?).to_string())
}

/// The fix sessions no record knows, at `now`, with the check's read `data`.
pub struct Strays<'a> {
    pub state_dir: &'a StateDir,
    pub data: &'a serde_json::Value,
    pub now: i64,
}

/// True when the kept read has `ticket` in Done.
fn closed(data: &serde_json::Value, ticket: &str) -> bool {
    read::all(data)
        .iter()
        .any(|row| row["key"] == ticket && read::done(row))
}

impl Strays<'_> {
    fn over(conn: &Connection, key: &str) -> bool {
        door::Kept::read(conn, "pr", key)
            .ok()
            .flatten()
            .and_then(|kept| prw_pr::pr::Pr::parse(&kept.state))
            .is_some_and(prw_pr::pr::Pr::has_ended)
    }

    /// The check's turn: each such session is ended; the lines say which.
    pub fn end(&self, conn: &Connection) -> Vec<String> {
        let Self {
            state_dir,
            data,
            now,
        } = *self;
        let owned: Vec<String> = Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .map(|one| one.host)
            .collect();
        let mut lines = Vec::new();
        for host in Client::new(state_dir).list() {
            let (id, ticket, number) = (
                host["id"].as_str().unwrap_or_default(),
                host["ticket"].as_str().unwrap_or_default(),
                host["pr"].as_str().unwrap_or_default(),
            );
            let since = host["since"].as_str().and_then(clock::parse).unwrap_or(now);
            let Some(key) = pr_of(id, ticket, number) else {
                continue;
            };
            if host["job"] != FIX
                || owned.iter().any(|one| one == id)
                || host["attached"] == true
                || now - since < IDLE
                || !closed(data, ticket)
                || !Self::over(conn, &key)
            {
                continue;
            }
            if Client::new(state_dir).end(id).is_ok() {
                lines.push(format!(
                "{key}: the session on {ticket} ended: ticket closed, PR merged or closed, idle {} h",
                (now - since) / 3600
            ));
            }
        }
        lines
    }
}
