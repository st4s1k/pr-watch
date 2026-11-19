//! A teammate's comment on a ticket with work in a PR brings its session back: the comment is told to the live session,
//! or the ended one goes on with it (`claude --resume`, the same conversation). Every check reads the comments of the
//! tickets building, testing, in a PR or finishing; the first read only marks what is there. Your own comments (the
//! status comment) never count. A comment not told because the session did not take it is told at the next check.
use prw_core::jira::{adf, Jira};
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::read;
use crate::ticket::Ticket;

const NOTE: &str = "ticket-comment-seen";
/// The steps a teammate's comment is told in.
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

/// What the session is told of `comments`, oldest first.
fn told(key: &str, comments: &[&Value]) -> String {
    let lines: Vec<String> = comments.iter().map(|one| line(one)).collect();
    format!(
        "PR Watch: a teammate commented on {key}.\n{}\nAnswer a question in the thread by the prw:prw-pr-implement skill's \
         rule 6; change nothing else unless the comment asks for it.",
        lines.join("\n")
    )
}

/// The check's turn: a teammate's comments on the tickets with work in a PR, told to their sessions.
pub struct Back<'a> {
    pub state_dir: &'a StateDir,
    pub jira: &'a Jira,
    pub data: &'a Value,
}

impl Back<'_> {
    /// The check's turn: one line for each comment told or not told.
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
                        lines.push(format!("{key}: a teammate's comment told to session {id}"))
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
