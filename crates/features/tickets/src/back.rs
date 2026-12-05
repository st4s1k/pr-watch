use prw_core::jira::adf;
use prw_core::jirarest::JiraRest;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::read;
use crate::ticket::Ticket;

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

fn told(key: &str, comments: &[&Value]) -> String {
    let lines: Vec<String> = comments.iter().map(|one| line(one)).collect();
    format!(
        "PR Watch: a teammate commented on {key}.\n{}\nAnswer a question in the thread by the prw:prw-pr-implement skill's \
         rule 6; change nothing else unless the comment asks for it.",
        lines.join("\n")
    )
}

pub struct Back<'a> {
    pub state_dir: &'a StateDir,
    pub jira: &'a dyn JiraRest,
    pub data: &'a Value,
}

impl Back<'_> {
    pub fn follow(&self, conn: &mut Connection) -> Vec<String> {
        let Self {
            state_dir,
            jira,
            data,
        } = *self;
        let me = data["me"].as_str().unwrap_or("");
        let mut lines = Vec::new();
        for (key, ticket) in Ticket::with_steps(conn, &read::all(data)) {
            if !STEPS.contains(&ticket.id()) || ticket.last_session(conn).is_none() {
                continue;
            }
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
                match ticket.tell(state_dir, conn, &told(&key, &new)) {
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
