use prw_core::jira::ticket::Sprint;
use prw_core::log::{self, OrLog};
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::read;
use crate::teammate::TeammateWait;
use crate::testing::Testing;

const SPRINT: &str = "ticket-sprint";

pub struct Left<'a> {
    pub state_dir: &'a StateDir,
    pub board: Option<&'a dyn TicketBoard>,
}

impl Left<'_> {
    pub fn keep_sprint(conn: &mut Db, row: &Value) {
        let key = row["key"].as_str().unwrap_or("");
        match row["sprint"]["name"].as_str() {
            Some(name) if row["sprint"]["state"] == "active" => {
                keep::Keep::on(conn)
                    .note_put(SPRINT, key, name)
                    .or_log("sprint note");
            }
            _ => {
                keep::Keep::on(conn)
                    .note_del(SPRINT, key)
                    .or_log("sprint note");
            }
        }
    }

    pub fn stop(&self, conn: &Db, key: &str) -> Option<String> {
        let (ticket_key, _) = TicketKey::parse_unit(key).ok()?;
        let board = self.board?;
        let me = board.me().ok()?;
        let ticket = board.read_ticket(&ticket_key, TicketScope::Check).ok()?;
        let tested = Testing::given(self.state_dir).named(&ticket.status.name);
        let kept = keep::Keep::on(conn)
            .note_get(SPRINT, ticket_key.as_str())
            .ok()
            .flatten();
        let mine = ticket.assignee.as_ref().is_some_and(|one| {
            me.account_id
                .as_ref()
                .is_some_and(|me_id| one.account_id.as_ref() == Some(me_id))
        });
        let waiting = TeammateWait::of(conn, ticket_key.as_str()).map_or_else(
            |why| {
                log::action(&format!(
                    "{ticket_key}: not judged as left: the kept tickets could not be read: {why}"
                ));
                true
            },
            |wait| wait.is_some(),
        );
        let why = if !mine && !tested && !waiting {
            "it is not yours in Jira any more".to_string()
        } else if ticket.status.category == "done" {
            "it is Done in Jira".to_string()
        } else {
            out_of(kept, ticket.sprints.as_deref())?
        };
        Some(format!(
        "Stop: {ticket_key}: {why}. Push nothing; leave your branch, your folder and the plan as they are."
    ))
    }
}

fn out_of(kept: Option<String>, sprints: Option<&[Sprint]>) -> Option<String> {
    let name = kept?;
    let sprints = sprints?;
    read::sprint(sprints)
        .is_none_or(|one| one["state"] != "active")
        .then(|| format!("it is out of {name} in Jira"))
}

#[cfg(test)]
#[path = "tests/left.rs"]
mod tests;
