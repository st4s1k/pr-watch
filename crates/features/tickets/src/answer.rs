use crate::Error;
use crate::InstructionsError;
use prw_core::config::Settings;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use serde_json::{json, Value};

use crate::question::Question;
use crate::repomove::{RepoMove, Restart};
use crate::ticket::Ticket;

const YES: [&str; 4] = ["yes", "y", "ok", "yes please"];
const FILE: &str = "answer.md";
const UNSENT: &str = "ticket-unsent";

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
            .map(|repo| repo.name)
            .find(|name| name.to_lowercase() == reply)
    }

    pub fn send(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        let Self { key, text } = *self;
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
        if let Some(name) = moved {
            let line = RepoMove::run(state_dir, conn, key, &name, &Restart::Now)?;
            Question::answered(reg, conn, key, now)?;
            return Ok(line);
        }
        let trimmed = Answer {
            key,
            text: text.trim(),
        };
        let id = trimmed
            .carried(state_dir, FILE)
            .and_then(|said| {
                let told = if target.is_some() {
                    format!("Your user asks, and has not decided: {said}\nAnswer them with `prw ask {key} --again \"<reply>\"`, then stop.")
                } else {
                    format!("Your user answers: {said}")
                };
                Ticket::of(conn, key).tell(state_dir, conn, &told)
            })
            .map_err(|why| {
                Error::Refused(match self.keep_unsent(conn, &question) {
                    Ok(()) => format!("Its session did not get your answer: {why}"),
                    Err(kept) => format!("Its session did not get your answer: {why} ({kept})"),
                })
            })?;
        Question::answered(reg, conn, key, now)?;
        Ok(format!("Sent to {id}"))
    }

    pub fn carried(&self, state_dir: &StateDir, file: &str) -> Result<String, Error> {
        let Self { key, text } = *self;
        if text.chars().count() <= Self::INLINE {
            return Ok(text.to_string());
        }
        let folder = state_dir.ticket_work(key);
        let path = folder.join(file);
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&path, text))
            .map_err(|why| InstructionsError::NotWritten {
                path: path.to_path_buf(),
                why,
            })?;
        Ok(format!(
            "their answer is long, so it is in {}: read all of it.",
            path.display()
        ))
    }

    pub fn keep_unsent(&self, conn: &mut Connection, question: &str) -> Result<(), Error> {
        let kept = json!({"question": question, "text": self.text}).to_string();
        keep::Keep::on(conn)
            .note_put(UNSENT, self.key, &kept)
            .map_err(Error::from)
    }

    pub fn unsent(conn: &Connection, key: &str, question: &str) -> Option<String> {
        let kept: Value =
            serde_json::from_str(&keep::Keep::on(conn).note_get(UNSENT, key).ok().flatten()?)
                .ok()?;
        (kept["question"] == question)
            .then(|| kept["text"].as_str().map(String::from))
            .flatten()
    }

    pub fn clear_unsent(conn: &mut Connection, key: &str) -> Result<(), Error> {
        keep::Keep::on(conn)
            .note_del(UNSENT, key)
            .map_err(Error::from)
    }
}

#[cfg(test)]
#[path = "tests/answer.rs"]
mod tests;
