use prw_core::check::Round;
use prw_core::sessions::Sessions;
use prw_sessions::record::Record;
use prw_store::store::{self, Connection};
use rusqlite::params;
use serde_json::{json, Value};

use crate::asks::Asks;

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

pub struct Told<'a> {
    sessions: &'a dyn Sessions,
    conn: &'a mut Connection,
}

impl<'a> Told<'a> {
    pub fn of(sessions: &'a dyn Sessions, conn: &'a mut Connection) -> Self {
        Self { sessions, conn }
    }

    fn session_of(&self, ask: &Value) -> Option<Record> {
        ask["session"]
            .as_str()
            .and_then(|raw| raw.parse().ok())
            .and_then(|id| Record::get(self.conn, &id).ok().flatten())
            .filter(|one| one.state != "ended")
            .or_else(|| {
                let story: prw_types::TicketKey = ask["story"].as_str()?.parse().ok()?;
                Record::story_of(self.conn, &story).ok()?
            })
    }

    fn take(&mut self, id: &str) -> bool {
        store::Store::write(self.conn, |tx| {
            let Some(mut found) = tx
                .query_row("SELECT data FROM ticket_asks WHERE id = ?1", [id], |row| {
                    row.get::<_, String>(0)
                })
                .ok()
                .and_then(|data| serde_json::from_str::<Value>(&data).ok())
            else {
                return Ok(false);
            };
            if found["state"] != "created" || found["told"] == true {
                return Ok(false);
            }
            found["told"] = json!(true);
            tx.execute(
                "UPDATE ticket_asks SET data = ?2 WHERE id = ?1",
                params![id, found.to_string()],
            )?;
            Ok::<_, rusqlite::Error>(true)
        })
        .unwrap_or(false)
    }

    pub fn tell(&mut self, ask: &Value) {
        let Some(session) = self.session_of(ask) else {
            return;
        };
        let id = ask["id"].as_str().unwrap_or("");
        if !self.take(id) {
            return;
        }
        let sent = session
            .host
            .as_ref()
            .is_some_and(|host| self.sessions.send(host, &line(ask)).is_ok());
        if !sent {
            Asks::edit(self.conn, id, &[], |one| one["told"] = json!(false));
        }
    }
}

pub fn sweep(round: &mut Round, sessions: &dyn Sessions) {
    let mut told = Told::of(sessions, &mut *round.conn);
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
