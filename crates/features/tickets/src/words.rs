//! What a ticket's own session says about it, as `prw step | ask | unask | question | decided | repo | ticket-needed`
//! (skills-prw/prw-pr-implement). Each is a move of a table or a kept note; a step, a question or a repo that is not one gets
//! one line saying why and nothing is kept.
use crate::Error;
use prw_core::config::Settings;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::{Registry, Who};
use serde_json::{json, Value};

use crate::asks::Asks;
use crate::claims::Claims;
use crate::event::StepEvent;
use crate::firstpr::FirstPr;
use crate::mirror::Mirror;
use crate::plan::Plan;
use crate::prs::Pr;
use crate::question::{NewQuestion, Question, QuestionEvent};
use crate::ticket::Ticket;
use crate::work::Work;

/// A step word: the event it is on the step table, and the state it reaches.
const STEPS: [(&str, StepEvent, &str); 7] = [
    ("read", StepEvent::Read, "read"),
    ("plan", StepEvent::Plan, "plan"),
    ("planned", StepEvent::Written, "plan_ready"),
    ("build", StepEvent::BuildIt, "build"),
    ("test", StepEvent::Test, "test"),
    ("pr", StepEvent::PrOpened, "pr"),
    ("done", StepEvent::Delivered, "moving_jira"),
];
/// The most characters of a reply: a line, not a report.
const LONGEST_REPLY: usize = 2000;

/// What the session `session` says about the ticket `key`.
pub struct Words<'a> {
    pub session: &'a str,
    pub key: &'a str,
}

impl Words<'_> {
    fn by(&self) -> Who<'_> {
        Who::Session(if self.session.is_empty() {
            "cli"
        } else {
            self.session
        })
    }

    /// `prw step <KEY> <word>`: the ticket's step as its session reports it. The step it is on already says nothing new.
    /// `pr` is the word `prw pr-staged` says for the session, once the PR exists: none open, it is refused. `done` on a ticket
    /// whose plan says `By hand:` makes it your own task too.
    pub fn step(
        &self,
        reg: &Registry,
        state_dir: &StateDir,
        conn: &mut Connection,
        word: &str,
        now: i64,
    ) -> Result<String, Error> {
        let Self { session, key } = *self;
        if word == "pr" && Ticket::of(conn, key).kept_state() != Some("pr") {
            let repo = Work::of(conn, key)
                .map(|here| here.repo)
                .unwrap_or_default();
            if FirstPr::open_one(conn, key, &repo).is_none() {
                return Err(Error::Refused(format!(
                    "{key}: no PR is open; `prw pr-staged` opens it and moves the step"
                )));
            }
        }
        let line = self.reached(reg, conn, word, now)?;
        // a ticket with a part by hand is your own task once its delivery is done
        let hand = (word == "done")
            .then(|| Plan::of(state_dir, key).hand)
            .flatten();
        let Some(what) = hand else {
            return Ok(line);
        };
        let by = if session.is_empty() { "cli" } else { session };
        let own = Claims::own(state_dir, reg, conn, key, by, &what, now)
            .unwrap_or_else(|refused| refused.to_string());
        Ok(format!("{line}\n{own}"))
    }

    /// The step a word reaches, with no look for a PR: `prw pr-staged` has just opened it.
    pub(crate) fn reached(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        word: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let (_, event, target) =
            STEPS
                .iter()
                .find(|(name, ..)| *name == word)
                .ok_or_else(|| {
                    let names: Vec<&str> = STEPS.iter().map(|(name, ..)| *name).collect();
                    Error::Refused(format!("{word} is not a step: {}", names.join(", ")))
                })?;
        let ticket = Ticket::of(conn, key);
        let at = ticket.kept_state().map(String::from);
        // `done` once the delivery is on to Jira's move or past it says nothing new
        if at.as_deref() == Some(target) || (word == "done" && at.as_deref() == Some("done")) {
            return Ok(format!("{key}: step {word}"));
        }
        let why = format!("its session reports {word}");
        ticket
            .advance((conn, reg), (*event, &why), self.by(), now)
            .map_err(|why| match at.as_deref() {
                // the door's refusal is a plain line (`Error::Stored`), so its words are all there is to read
                Some(from) if !why.to_string().contains("is in ") => Error::Refused(format!(
                    "{key} is in {from}: {word} is not a step from there ({why})"
                )),
                _ => why,
            })?;
        match word {
            "planned" => {
                let repo = Work::of(conn, key)
                    .map_or_else(String::new, |work| format!("Repo: {}", work.repo));
                Mirror { key, now }.show(
                    conn,
                    "plan",
                    &repo,
                    "session",
                    json!({"label": format!("The plan · {key}")}),
                );
            }
            "pr" => Mirror { key, now }.show(
                conn,
                "pr-ready",
                &format!("{key}: the PR is open"),
                "session",
                json!({}),
            ),
            _ => {}
        }
        Ok(format!("{key}: step {word}"))
    }

    /// `prw ask <KEY> "<question>"`: one question for you, or a round (`questions`, round.rs: `text` holds them as one
    /// line); the session then waits for the answer.
    pub fn ask(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        text: &str,
        questions: &[Value],
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        if text.trim().is_empty() {
            return Err(Error::Usage("usage: prw ask <KEY> \"<question>\""));
        }
        if Question::asked(conn, key).is_some() {
            return Err(Error::Refused(format!(
                "{key} has a question open: take it back with `prw unask` first"
            )));
        }
        Question::advance(reg, conn, key, QuestionEvent::Ask, self.by(), now)?;
        keep::Keep::on(conn).note_put(Question::ASKED, key, text.trim())?;
        keep::Keep::on(conn).note_del(Question::REPLY, key)?;
        crate::round::Round::keep(conn, key, text.trim(), questions)?;
        Mirror { key, now }.show(conn, "ask", text.trim(), "session", json!({}));
        Ok(format!(
            "{key}: asked; wait for the answer, PR Watch brings it"
        ))
    }

    /// `prw ask <KEY> --again "<reply>"`: your answer was a question; the session replies and your question opens again, as it
    /// was. Only right after your answer: a step or a new ask since ends it.
    pub fn ask_again(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        reply: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let reply = reply.trim();
        if reply.is_empty() {
            return Err(Error::Usage("usage: prw ask <KEY> --again \"<reply>\""));
        }
        if reply.chars().count() > LONGEST_REPLY {
            return Err(Error::Refused(format!(
                "a reply is 1 to {LONGEST_REPLY} characters"
            )));
        }
        if Question::asked(conn, key).is_some() {
            return Err(Error::Refused(format!(
                "{key} has a question open: your user has not answered it yet"
            )));
        }
        if Question::of(conn, key).state().is_none() {
            return Err(Error::Refused(format!(
                "{key} never asked: `--again` reopens a question your user answered"
            )));
        }
        if !Question::answered_last(conn, key) {
            return Err(Error::Refused(format!(
                "{key}: a step or a new ask came after the answer: ask with `prw ask`"
            )));
        }
        Question::advance(reg, conn, key, QuestionEvent::Ask, self.by(), now)?;
        keep::Keep::on(conn).note_put(Question::REPLY, key, reply)?;
        Mirror { key, now }.show(conn, "say", reply, "session", json!({}));
        Ok(format!(
            "{key}: answered and asked again; wait for the answer, PR Watch brings it"
        ))
    }

    /// `prw unask <KEY> "<why>"`: the session takes its open question back, answered elsewhere.
    pub fn unask(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        if why.trim().is_empty() {
            return Err(Error::Usage("usage: prw unask <KEY> \"<why>\""));
        }
        if Question::asked(conn, key).is_none() {
            return Err(Error::Refused(format!("{key} has no open question")));
        }
        Question::advance(reg, conn, key, QuestionEvent::Answer, self.by(), now)?;
        keep::Keep::on(conn).note_del(Question::REPLY, key)?;
        Mirror { key, now }.show(
            conn,
            "status",
            &format!("It took back its question: {}", why.trim()),
            "app",
            json!({}),
        );
        Ok(format!("{key}: question taken back"))
    }

    /// `prw question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<n>]`: a question for someone
    /// else, in parts; the session goes on with what it does not block.
    pub fn question(
        &self,
        conn: &mut Connection,
        given: &[(&str, Option<&str>)],
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let flag = |name: &str| {
            given
                .iter()
                .find_map(|(flag, value)| (*flag == name).then_some(*value).flatten())
        };
        let (Some(role), Some(blocks), Some(file)) =
            (flag("--for"), flag("--blocks"), flag("--file"))
        else {
            return Err(Error::Usage("usage: prw question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>]"));
        };
        let parts: Value = std::fs::read_to_string(file)
            .map_err(|why| Error::Refused(format!("{file} cannot be read: {why}")))
            .and_then(|text| {
                serde_json::from_str(&text)
                    .map_err(|why| Error::Refused(format!("{file} is not JSON: {why}")))
            })?;
        let id = Question::add(
            conn,
            key,
            &NewQuestion {
                role,
                blocks,
                parts: &parts,
                pr: flag("--pr"),
                decision: None,
            },
            now,
        )?;
        let blocking = match Question::blocks_text(blocks) {
            "" => "it blocks nothing".to_string(),
            text => format!("it blocks {text}"),
        };
        Ok(format!(
            "{key}: question {id} for {role} kept; {blocking}: go on with the rest"
        ))
    }

    /// `prw decided <KEY> <id> "<what it read>"`: the answer to that question read, in one line.
    pub fn decided(&self, conn: &mut Connection, id: &str, read: &str) -> Result<String, Error> {
        let key = self.key;
        let mut all = Question::all(conn, key);
        let one = all
            .iter_mut()
            .find(|one| one["id"] == id)
            .ok_or_else(|| Error::NoQuestion {
                key: key.to_string(),
                id: id.to_string(),
            })?;
        one["decided"] = json!(read);
        Question::keep_all(conn, key, &all)?;
        Ok(format!("{key}: kept what you read of {id}"))
    }

    /// `prw ticket-needed <KEY> --what <line> --why <line>`: a new ticket is needed; it shows on the story's row and in the
    /// Ticket chat. The same ask said again counts one more.
    pub fn ticket_needed(
        &self,
        conn: &mut Connection,
        what: &str,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        const USAGE: &str =
            "usage: prw ticket-needed <KEY> --what \"<one line>\" --why \"<one line>\"";
        let key = self.key;
        if !Self::valid_key(key) || what.trim().is_empty() || why.trim().is_empty() {
            return Err(Error::Usage(USAGE));
        }
        let story = Story::of(conn, key).key;
        let (found, again) = Asks::ask(conn, key, &story, what, why, self.session, now)
            .map_err(|wrong| Error::Refused(format!("{wrong}\n{USAGE}")))?;
        let id = found["id"].as_str().unwrap_or("");
        if !again {
            let text = format!(
                "What: {}\nWhy: {}",
                found["what"].as_str().unwrap_or(""),
                found["why"].as_str().unwrap_or("")
            );
            Mirror { key, now }.show(
                conn,
                "ticket-needed",
                &text,
                "session",
                json!({"label": "A ticket is needed", "id": id}),
            );
        }
        Ok(format!("{key}: a ticket is needed; it shows on My tickets. Go on with your own work: PR Watch tells you its key once it is created. Its id is {id}.{}", if again { " (asked again)" } else { "" }))
    }

    /// `prw ticket-needed-done <KEY> <id> --why <line>`: the story's own session takes its ask back, because the work went
    /// into a PR of its own ticket. The ask leaves My tickets at once. An ask of another story is refused and stays.
    pub fn ticket_needed_done(
        &self,
        conn: &mut Connection,
        id: &str,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        const USAGE: &str = "usage: prw ticket-needed-done <KEY> <id> --why \"<one line>\"";
        let Self { session, key } = *self;
        if !Self::valid_key(key) || id.is_empty() || why.trim().is_empty() {
            return Err(Error::Usage(USAGE));
        }
        let story = Story::of(conn, key).key;
        Asks::withdraw(conn, id, &story, why, session, now)
            .map_err(|wrong| Error::Refused(format!("{wrong}\n{}", Asks::waiting(conn, &story))))?;
        Mirror { key, now }.show(
            conn,
            "status",
            &format!("It took back its ask for a ticket: {}", why.trim()),
            "app",
            json!({}),
        );
        Ok(format!("{key}: ask {id} closed; it left My tickets."))
    }

    fn valid_key(key: &str) -> bool {
        key.split_once('-').is_some_and(|(project, number)| {
            project
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
                && project
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                && !number.is_empty()
                && number.chars().all(|c| c.is_ascii_digit())
        })
    }

    /// The repo move `name` asks for this ticket, checked: the work it moves, or why not. A move needs a watched repo,
    /// a different one, and no open PR (that PR is in the old repo).
    pub fn move_check(
        &self,
        state_dir: &StateDir,
        conn: &Connection,
        name: &str,
    ) -> Result<Work, Error> {
        let key = self.key;
        let now = Work::of(conn, key).ok_or_else(|| Error::NoSessionWorks(key.to_string()))?;
        let watched: Vec<String> = Settings::of(state_dir)
            .watched()
            .into_iter()
            .map(|repo| repo.name)
            .collect();
        if !watched.iter().any(|one| one == name) {
            return Err(Error::Refused(format!(
                "{name} is not one of your repos: {}",
                watched.join(", ")
            )));
        }
        if now.repo == name {
            return Err(Error::Refused(format!("{key} is in {name} already")));
        }
        if Pr::by_ticket(conn)
            .get(key)
            .is_some_and(|prs| prs.iter().any(Pr::open))
        {
            return Err(Error::Refused(format!(
                "{key} has an open PR in {}: it stays there",
                now.repo
            )));
        }
        Ok(now)
    }

    /// The line of a finished move.
    pub fn moved_line(name: &str) -> String {
        format!("Moved to {name}: its session starts there.")
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
