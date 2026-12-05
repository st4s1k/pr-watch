use prw_core::cli::Cli;
use prw_core::jira::adf;
use prw_core::jirarest::JiraRest;
use prw_core::keep;
use prw_core::store::Connection;
use serde_json::Value;

use crate::read;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const NOTE: &str = "ticket-comment-seen";
const STEPS: [&str; 4] = ["build", "test", "pr", "finishing"];

fn id_of(comment: &Value) -> u64 {
    comment["id"]
        .as_str()
        .and_then(|id| id.parse().ok())
        .unwrap_or(0)
}

fn line(comment: &Value) -> String {
    format!(
        "{}: {}",
        comment["author"]["displayName"]
            .as_str()
            .unwrap_or("Someone"),
        adf::plain(&comment["body"]).trim()
    )
}

pub(crate) fn told(key: &str, comments: &[&Value], cli: Cli) -> String {
    let lines: Vec<String> = comments.iter().map(|one| line(one)).collect();
    format!(
        "PR Watch: a teammate commented on {key}.\n{}\nAnswer a question in the thread by the {} skill's \
         rule 6; change nothing else unless the comment asks for it.",
        lines.join("\n"),
        cli.skill_name("prw-pr-implement")
    )
}

pub struct Back<'a> {
    pub jira: &'a dyn JiraRest,
    pub data: &'a Value,
}

impl Back<'_> {
    pub fn follow(&self, conn: &mut Connection, run: &TicketRun<'_>) -> Vec<String> {
        let Self { jira, data } = *self;
        let me = data["me"].as_str().unwrap_or("");
        let mut lines = Vec::new();
        for (key, ticket) in Ticket::with_steps(conn, &read::all(data)) {
            if !STEPS.contains(&ticket.id()) {
                continue;
            }
            let Some(session) = ticket.last_session(conn) else {
                continue;
            };
            let Ok(mut found) = prw_jira::Issue::of(jira, &key).comments() else {
                continue;
            };
            found.retain(|one| one["author"]["displayName"].as_str() != Some(me));
            found.sort_by_key(id_of);
            let newest = found.last().map_or(0, id_of);
            let seen: Option<u64> = keep::Keep::on(conn)
                .note_get(NOTE, &key)
                .ok()
                .flatten()
                .and_then(|text| text.parse().ok());
            let new: Vec<&Value> = found
                .iter()
                .filter(|one| seen.is_some_and(|seen| id_of(one) > seen))
                .collect();
            if !new.is_empty() {
                match run.tell(conn, &key, &told(&key, &new, session.cli)) {
                    Ok(id) => {
                        lines.push(format!("{key}: a teammate's comment told to session {id}"));
                    }
                    Err(why) => {
                        lines.push(format!("{key}: a teammate's comment was not told: {why}"));
                        continue;
                    }
                }
            }
            if seen != Some(newest) {
                let _ = keep::Keep::on(conn).note_put(NOTE, &key, &newest.to_string());
            }
        }
        lines
    }
}
