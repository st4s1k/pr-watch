use prw_core::sessions::Sessions;
use prw_core::state::State;
use prw_sessions::record::Record;
use prw_store::door;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::prkey::PrKey;

use crate::read;

const IDLE: i64 = 3600;
const FIX: &str = "fix";

fn pr_of(id: &str, ticket: &str, number: &str) -> Option<String> {
    let repo = id
        .strip_prefix(&format!("{ticket}-"))?
        .strip_suffix(&format!("-{number}-{FIX}"))?;
    Some(PrKey::new(repo.parse().ok()?, number.parse().ok()?).to_string())
}

pub struct Strays<'a> {
    pub sessions: &'a dyn Sessions,
    pub data: &'a serde_json::Value,
    pub now: i64,
}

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

    pub fn end(&self, conn: &Connection) -> Vec<String> {
        let Self {
            sessions,
            data,
            now,
        } = *self;
        let owned: Vec<String> = Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|one| one.host.map(|host| host.to_string()))
            .collect();
        let mut lines = Vec::new();
        for host in sessions.list() {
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
            if let Ok(session_id) = id.parse::<prw_types::SessionId>() {
                if sessions.end(&session_id).is_ok() {
                    lines.push(format!(
                "{key}: the session on {ticket} ended: ticket closed, PR merged or closed, idle {} h",
                (now - since) / 3600
            ));
                }
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/strays.rs"]
mod tests;
