//! Telling an ask's new key: the asking session hears it, or, when that one ended, the story's running session. A tell
//! that fails is tried again at each check, and each key is sent once (`Told::take` takes it before the send).
use prw_core::check::Round;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_sessions::record::{self, Record};
use rusqlite::params;
use serde_json::{json, Value};

use crate::asks::Asks;

/// What the session hears once the ticket exists: the key, the ask it answers, the story it is a subtask of, whether it
/// is yours, and where to put it.
fn line(ask: &Value) -> String {
    let field = |name: &str| ask[name].as_str().unwrap_or("");
    let owner = if ask["yours"] == true {
        ", assigned to your user"
    } else {
        ""
    };
    format!(
        "PR Watch: {} is created for your ask {} \"{}\": a subtask of {}{owner}. Put it in the story's status comment \
         under Waiting on; its work starts from My tickets in its own repo. Go on with yours.",
        field("created"),
        field("id"),
        field("what"),
        field("story"),
    )
}

/// The tells of one state folder's asks, over its connection.
pub struct Told<'a> {
    state_dir: &'a StateDir,
    conn: &'a mut Connection,
}

impl<'a> Told<'a> {
    pub fn of(state_dir: &'a StateDir, conn: &'a mut Connection) -> Self {
        Self { state_dir, conn }
    }

    /// The asking session when it still runs, else the story's running session.
    fn session_of(&self, ask: &Value) -> Option<Record> {
        record::get(self.conn, ask["session"].as_str().unwrap_or(""))
            .ok()
            .flatten()
            .filter(|one| one.state != "ended")
            .or_else(|| record::story_of(self.conn, ask["story"].as_str().unwrap_or("")).ok()?)
    }

    /// Takes the telling of a created ask's key: true once, for the one that sends it. A second asker finds it taken.
    fn take(&mut self, id: &str) -> bool {
        let Ok(tx) = store::write(self.conn) else {
            return false;
        };
        let Some(mut found) = tx
            .query_row("SELECT data FROM ticket_asks WHERE id = ?1", [id], |row| {
                row.get::<_, String>(0)
            })
            .ok()
            .and_then(|data| serde_json::from_str::<Value>(&data).ok())
        else {
            return false;
        };
        if found["state"] != "created" || found["told"] == true {
            return false;
        }
        found["told"] = json!(true);
        tx.execute(
            "UPDATE ticket_asks SET data = ?2 WHERE id = ?1",
            params![id, found.to_string()],
        )
        .is_ok()
            && tx.commit().is_ok()
    }

    /// Tells the ask's session its new key, once; a send that fails leaves it to the next check.
    pub fn tell(&mut self, ask: &Value) {
        let Some(session) = self.session_of(ask) else {
            return;
        };
        let id = ask["id"].as_str().unwrap_or("");
        if !self.take(id) {
            return;
        }
        if Client::new(self.state_dir)
            .send(&session.host, &line(ask))
            .is_err()
        {
            Asks::edit(self.conn, id, &[], |one| one["told"] = json!(false));
        }
    }
}

/// After each check: a shown created ask whose key nobody heard yet is told.
pub(crate) fn sweep(round: &mut Round) {
    let mut told = Told::of(round.state_dir, &mut *round.conn);
    let all = Asks::all(told.conn);
    for ask in all {
        if ask["state"] == "created"
            && ask["hidden"] != true
            && ask["told"] != true
            && ask["created"] != ""
        {
            told.tell(&ask);
        }
    }
}

#[cfg(test)]
#[path = "tests/told.rs"]
mod tests;
