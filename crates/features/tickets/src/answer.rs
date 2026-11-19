//! Your answer to a ticket's open question, as the card's Send sends it. The reply to a "Move to <repo>?" moves the
//! work only on a yes or a watched repo's name; any other reply is a question to the session, which answers and asks
//! again. Any other question is answered by the reply. The answer is a message, not a move: it carries the step's
//! version and nothing else.
//!
//! A short answer is in the message itself; one longer than `INLINE` characters is written to a file in the ticket's
//! folder and the message names it, as the session reads a file whole but may copy a long message by hand.
//!
//! An answer that did not reach its session is kept with the question it answers, so the card's box holds it till it
//! arrives: answering the question drops it, and so does a new question (its text differs).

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
/// A longer answer, in the ticket's folder.
const FILE: &str = "answer.md";
const UNSENT: &str = "ticket-unsent";

/// Your answer `text` to a question of `key`.
pub struct Answer<'a> {
    pub key: &'a str,
    pub text: &'a str,
}

impl Answer<'_> {
    /// Characters an answer may have to go in the message itself.
    pub const INLINE: usize = 2000;

    /// The repo a "Move to <repo>?" question asks about.
    fn move_target(question: &str) -> Option<String> {
        let lowered = question.trim().to_lowercase();
        let rest = lowered.strip_prefix("move to ")?;
        let word = rest
            .split_whitespace()
            .next()?
            .trim_end_matches(['?', '.', ',']);
        (!word.is_empty()).then(|| word.to_string())
    }

    /// The repo a reply to a move question picks: the question's own on a yes, else the watched repo it names.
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

    /// Send under a question: (the chat's line).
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
                // the box keeps your words, and the question stays open, till they arrive
                Error::Refused(match self.keep_unsent(conn, &question) {
                    Ok(()) => format!("Its session did not get your answer: {why}"),
                    Err(kept) => format!("Its session did not get your answer: {why} ({kept})"),
                })
            })?;
        Question::answered(reg, conn, key, now)?;
        Ok(format!("Sent to {id}"))
    }

    /// The answer as the message carries it: itself when it fits, else written to `file` in the key's folder and
    /// named.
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

    /// Keep the answer as the unsent answer to `question`.
    pub fn keep_unsent(&self, conn: &mut Connection, question: &str) -> Result<(), Error> {
        let kept = json!({"question": question, "text": self.text}).to_string();
        keep::Keep::on(conn)
            .note_put(UNSENT, self.key, &kept)
            .map_err(Error::from)
    }

    /// The words of `key`'s unsent answer, when they answer `question`.
    pub fn unsent(conn: &Connection, key: &str, question: &str) -> Option<String> {
        let kept: Value =
            serde_json::from_str(&keep::Keep::on(conn).note_get(UNSENT, key).ok().flatten()?)
                .ok()?;
        (kept["question"] == question)
            .then(|| kept["text"].as_str().map(String::from))
            .flatten()
    }

    /// The question is answered: nothing is unsent.
    pub fn clear_unsent(conn: &mut Connection, key: &str) -> Result<(), Error> {
        keep::Keep::on(conn)
            .note_del(UNSENT, key)
            .map_err(Error::from)
    }
}

#[cfg(test)]
#[path = "tests/answer.rs"]
mod tests;
