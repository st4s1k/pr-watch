use prw_core::log::OrLog;
use prw_core::sessions::Sessions;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::check::Round;
use prw_store::store::{params, Db, SqlError};
use prw_types::statedir::StateDir;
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

pub struct Told<'a, L: Lane = Direct<'a>> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    lane: L,
}

impl<'a> Told<'a> {
    pub fn of(state_dir: &'a StateDir, sessions: &'a dyn Sessions, conn: &'a mut Db) -> Self {
        Self::over(state_dir, sessions, Direct::on(conn))
    }
}

impl<'a, L: Lane> Told<'a, L> {
    pub fn over(state_dir: &'a StateDir, sessions: &'a dyn Sessions, lane: L) -> Self {
        Self {
            state_dir,
            sessions,
            lane,
        }
    }

    fn session_of(&self, ask: &Value) -> Option<Record> {
        self.lane
            .read(|conn| {
                ask["session"]
                    .as_str()
                    .and_then(|raw| raw.parse().ok())
                    .and_then(|id| Record::get(conn, &id).ok().flatten())
                    .filter(|one| one.state != "ended")
                    .or_else(|| {
                        let story: prw_types::TicketKey = ask["story"].as_str()?.parse().ok()?;
                        Record::story_of(conn, &story).ok()?
                    })
            })
            .ok()
            .flatten()
    }

    fn take(&self, id: &str) -> bool {
        let id = id.to_string();
        self.lane
            .write(move |conn| {
                conn.write(|tx| {
                    let Some(mut found) = tx
                        .query_opt("SELECT data FROM ticket_asks WHERE id = ?1", [&id], |row| {
                            row.get::<_, String>(0)
                        })?
                        .and_then(|data| serde_json::from_str::<Value>(&data).ok())
                    else {
                        return Ok(false);
                    };
                    if found["state"] != "created" || found["told"] == true {
                        return Ok(false);
                    }
                    found["told"] = json!(true);
                    tx.exec(
                        "UPDATE ticket_asks SET data = ?2 WHERE id = ?1",
                        params![id, found.to_string()],
                    )?;
                    Ok::<_, SqlError>(true)
                })
                .unwrap_or(false)
            })
            .unwrap_or(false)
    }

    pub fn tell(&self, ask: &Value) {
        let Some(session) = self.session_of(ask) else {
            return;
        };
        let id = ask["id"].as_str().unwrap_or("");
        if !self.take(id) {
            return;
        }
        let sent = session.host.as_ref().is_some_and(|host| {
            Sender::new(self.state_dir, self.sessions)
                .to_host(host, &line(ask))
                .is_ok_and(|sent| sent == Sent::Typed)
        });
        if !sent {
            let id = id.to_string();
            self.lane
                .write(move |conn| Asks::edit(conn, &id, &[], |one| one["told"] = json!(false)))
                .or_log("untold ask");
        }
    }
}

pub fn sweep(round: &mut Round, sessions: &dyn Sessions) {
    let all = Asks::all(round.conn);
    let told = Told::of(round.state_dir, sessions, &mut *round.conn);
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
