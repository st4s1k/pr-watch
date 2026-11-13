//! Your answer to a ticket's open question, as the card's Send sends it. The reply to a "Move to <repo>?" moves the
//! work only on a yes or a watched repo's name; any other reply is a question to the session, which answers and asks
//! again. Any other question is answered by the reply. The answer is a message, not a move: it carries the step's
//! version and nothing else.

use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use serde_json::Value;

use crate::repomove::{move_repo, Restart};
use crate::ticket::Ticket;
use crate::{longanswer, unsent, words};

const YES: [&str; 4] = ["yes", "y", "ok", "yes please"];
/// A longer answer, in the ticket's folder.
const FILE: &str = "answer.md";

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
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    (key, text): (&str, &str),
    version: &Value,
    now: i64,
) -> Result<String, String> {
    Ticket::of(conn, key).pinned(version)?;
    if text.trim().is_empty() {
        return Err("Write your answer".into());
    }
    let question = words::asked(conn, key).ok_or_else(|| format!("{key} asks nothing now"))?;
    let target = move_target(&question);
    let moved = target
        .as_deref()
        .and_then(|target| picked(state_dir, text, target));
    if let Some(name) = moved {
        let line = move_repo(state_dir, conn, key, &name, &Restart::Now)?;
        words::answered(reg, conn, key, now)?;
        return Ok(line);
    }
    let id = longanswer::carried(state_dir, key, FILE, text.trim())
        .and_then(|said| {
            let told = if target.is_some() {
                format!("Your user asks, and has not decided: {said}\nAnswer them in your reply, then ask your question again with `prw ask`.")
            } else {
                format!("Your user answers: {said}")
            };
            Ticket::of(conn, key).tell(state_dir, conn, &told)
        })
        .map_err(|why| {
            // the box keeps your words, and the question stays open, till they arrive
            match unsent::keep_text(conn, key, (&question, text)) {
                Ok(()) => format!("Its session did not get your answer: {why}"),
                Err(kept) => format!("Its session did not get your answer: {why} ({kept})"),
            }
        })?;
    words::answered(reg, conn, key, now)?;
    Ok(format!("Sent to {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_question_names_its_repo() {
        assert_eq!(move_target("Move to orders?"), Some("orders".into()));
        assert_eq!(move_target("Which repo?"), None);
    }
}
