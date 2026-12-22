use std::collections::HashMap;

use prw_core::cli::Cli;
use prw_core::jira::ticket::Comment;
use prw_core::log::{self, OrLog};
use prw_core::ticketboard::TicketBoard;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};
use prw_types::outside::Outside;
use prw_types::TicketKey;
use serde_json::Value;

use crate::heard::Heard;
use crate::read;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const NOTE: &str = "ticket-comment-seen";
const UPDATED: &str = "ticket-comment-updated";
const STEPS: [&str; 4] = ["build", "test", "pr", "finishing"];

fn id_of(comment: &Comment) -> u64 {
    comment.id.parse().unwrap_or(0)
}

fn line(comment: &Comment) -> String {
    let who = if comment.author.display_name.is_empty() {
        "Someone"
    } else {
        &comment.author.display_name
    };
    Outside::wrap("Jira comment", Some(who), comment.text().trim())
}

pub(crate) fn told(key: &str, comments: &[&Comment], cli: Cli) -> String {
    let lines: Vec<String> = comments.iter().map(|one| line(one)).collect();
    format!(
        "PR Watch: a teammate commented on {key}.\n{}\nAnswer a question in the thread by the {} skill's \
         rule 6. If the comment asks for a change inside this ticket's scope (the ticket's description, \
         acceptance criteria, or its open PR), do it. If it is outside that scope or you are unsure, \
         build nothing for it and ask your user with `ticket-workflow ask {key}`, naming who asked and \
         quoting their words.",
        lines.join("\n"),
        cli.skill_name("prw-pr-implement")
    )
}

struct Followed {
    seen: Option<u64>,
    updated: Option<String>,
}

impl Followed {
    fn read(conn: &Db, key: &str) -> Result<Self, Failure> {
        let notes = keep::Keep::on(conn);
        let seen = notes.note_get(NOTE, key)?;
        Ok(Self {
            seen: seen.map(|id| id.parse().map_err(refused)).transpose()?,
            updated: notes.note_get(UPDATED, key)?,
        })
    }
}

pub struct Back<'a> {
    pub board: &'a dyn TicketBoard,
    pub data: &'a Value,
}

impl Back<'_> {
    pub fn follow(&self, conn: &mut Db, run: &TicketRun<'_>) -> Vec<String> {
        let Self { board, data } = *self;
        let me = data["me"].as_str().unwrap_or("");
        let row_updated: HashMap<&str, Option<&str>> = data["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                let updated = row["updated"].as_str().filter(|s| !s.is_empty());
                Some((key, updated))
            })
            .collect();
        let mut lines = Vec::new();
        for (key, ticket) in Ticket::with_steps(conn, &read::all(data)) {
            if !STEPS.contains(&ticket.id()) {
                continue;
            }
            let Some(session) = ticket.last_session_shown(conn) else {
                continue;
            };
            let Ok(ticket_key) = key.parse::<TicketKey>() else {
                continue;
            };
            let Some(current_updated) = row_updated.get(key.as_str()).copied() else {
                continue;
            };
            let kept = match Followed::read(conn, &key) {
                Ok(kept) => kept,
                Err(why) => {
                    log::action(&format!(
                        "tickets: {key}: what its session was told cannot be read, its comments wait: {why}"
                    ));
                    continue;
                }
            };
            if current_updated.is_some() && kept.updated.as_deref() == current_updated {
                continue;
            }
            let Ok(mut found) = board.comments(&ticket_key) else {
                continue;
            };
            found.retain(|one| me.is_empty() || one.author.display_name != me);
            found.sort_by_key(id_of);
            let newest = found.last().map_or(0, id_of);
            let new: Vec<&Comment> = found
                .iter()
                .filter(|one| kept.seen.is_some_and(|seen| id_of(one) > seen))
                .collect();
            if !new.is_empty() {
                match run.tell(conn, &key, &told(&key, &new, session.cli)) {
                    Ok(Heard::Typed(id)) => {
                        lines.push(format!("{key}: a teammate's comment told to session {id}"));
                    }
                    Ok(Heard::Waits(id, wait)) => {
                        lines.push(format!(
                            "{key}: session {id} {wait}, the comment is told after"
                        ));
                        continue;
                    }
                    Err(why) => {
                        lines.push(format!("{key}: a teammate's comment was not told: {why}"));
                        continue;
                    }
                }
            }
            if kept.seen != Some(newest) {
                keep::Keep::on(conn)
                    .note_put(NOTE, &key, &newest.to_string())
                    .or_log("back note");
            }
            if let Some(cur) = current_updated {
                keep::Keep::on(conn)
                    .note_put(UPDATED, &key, cur)
                    .or_log("back updated");
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/back.rs"]
mod tests;
