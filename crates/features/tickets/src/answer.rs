use crate::Error;
use crate::Heard;
use crate::InstructionsError;
use prw_core::config::Settings;
use prw_sessions::lane::Lane;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{StateVersion, TicketKey};
use std::sync::Arc;

use crate::question::Question;
use crate::repomove::{RepoMove, Restart};
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const YES: [&str; 4] = ["yes", "y", "ok", "yes please"];
const FILE: &str = "answer.md";

struct Planned {
    question: String,
    asks_move: bool,
    moved: Option<String>,
}

pub struct Answer<'a> {
    pub key: &'a str,
    pub text: &'a str,
}

impl Answer<'_> {
    pub const INLINE: usize = 2000;

    fn move_target(question: &str) -> Option<String> {
        let lowered = question.trim().to_lowercase();
        let rest = lowered.strip_prefix("move to ")?;
        let word = rest
            .split_whitespace()
            .next()?
            .trim_end_matches(['?', '.', ',']);
        (!word.is_empty()).then(|| word.to_string())
    }

    fn picked(state_dir: &StateDir, reply: &str, target: &str) -> Option<String> {
        let reply = reply.trim().trim_end_matches(['.', '!']).to_lowercase();
        if YES.contains(&reply.as_str()) {
            return Some(target.to_string());
        }
        Settings::of(state_dir)
            .watched()
            .into_iter()
            .map(|repo| repo.name.to_string())
            .find(|name| name.to_lowercase() == reply)
    }

    fn planned(
        conn: &Db,
        state_dir: &StateDir,
        key: &str,
        text: &str,
        version: Option<StateVersion>,
    ) -> Result<Planned, Error> {
        Ticket::of(conn, key).pinned(version)?;
        if text.trim().is_empty() {
            return Err(Error::Refused("Write your answer".into()));
        }
        let question = Question::asked(conn, key)
            .ok_or_else(|| Error::Refused(format!("{key} asks nothing now")))?;
        let target = Self::move_target(&question);
        let moved = target
            .as_deref()
            .and_then(|target| Self::picked(state_dir, text, target));
        Ok(Planned {
            question,
            asks_move: target.is_some(),
            moved,
        })
    }

    pub fn send_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        run: &TicketRun<'_>,
        version: Option<StateVersion>,
        now: i64,
    ) -> Result<String, Error> {
        let Self { key, text } = *self;
        let state_dir = run.state_dir;
        let Planned {
            question,
            asks_move,
            moved,
        } = lane.read(|conn| Self::planned(conn, state_dir, key, text, version))??;
        if let Some(name) = moved {
            let line = RepoMove {
                state_dir,
                sessions: run.sessions,
                programs: run.programs,
                jira: run.jira,
                git: run.git,
                branches: run.branches,
            }
            .run_in(lane, key, &name, &Restart::Now)?;
            Self::close_in(reg, lane, key, &question, now)?;
            return Ok(line);
        }
        let trimmed = Answer {
            key,
            text: text.trim(),
        };
        let id = trimmed
            .carried(state_dir, FILE)
            .and_then(|said| {
                let told = if asks_move {
                    format!("Your user asks, and has not decided: {said}\nAnswer them with `ticket-workflow ask {key} --again \"<reply>\"`, then stop.")
                } else {
                    format!("Your user answers: {said}")
                };
                lane.read(|conn| run.tell(conn, key, &told))?
                    .and_then(Heard::typed)
            })
            .map_err(|why| Error::Refused(format!("Its session did not get your answer: {why}")))?;
        Self::close_in(reg, lane, key, &question, now)?;
        Ok(format!("Sent to {id}"))
    }

    fn close_in(
        reg: &Arc<Registry>,
        lane: &impl Lane,
        key: &str,
        question: &str,
        now: i64,
    ) -> Result<(), Error> {
        let (reg, key, question) = (Arc::clone(reg), key.to_string(), question.to_string());
        lane.write(move |conn| Question::answered_asked(&reg, conn, &key, &question, now))?
    }

    pub fn carried(&self, state_dir: &StateDir, file: &str) -> Result<String, Error> {
        let Self { key, text } = *self;
        if text.chars().count() <= Self::INLINE {
            return Ok(text.to_string());
        }
        let (ticket, _) =
            TicketKey::parse_unit(key).map_err(|_| Error::NoJiraKey(key.to_string()))?;
        let folder = state_dir.ticket_work(&ticket);
        let path = folder.join(file);
        prw_core::safefile::SafeFile::write(&path, text.as_bytes()).map_err(|why| {
            InstructionsError::NotWritten {
                path: path.clone(),
                why,
            }
        })?;
        Ok(format!(
            "their answer is long, so it is in {}: read all of it.",
            path.display()
        ))
    }
}

#[cfg(test)]
#[path = "tests/answer.rs"]
mod tests;
