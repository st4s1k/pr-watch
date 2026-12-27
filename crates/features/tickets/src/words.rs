use crate::Error;
use prw_core::config::Settings;
use prw_core::table::Who;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::end::End;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_store::story::Story;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use std::collections::HashSet;

use crate::asks::Asks;
use crate::children::Children;
use crate::claims::Claims;
use crate::donewords::DoneWords;
use crate::event::StepEvent;
use crate::firstpr::FirstPr;
use crate::localwork::LocalWork;
use crate::mirror::Mirror;
use crate::order::{Needs, ENDED};
use crate::prs::{Pr, TicketPrs};
use crate::question::{NewQuestion, Question, QuestionEvent};
use crate::read::{self, Read};
use crate::steps::Steps;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::triage::Triage;
use crate::work::Work;

const STEPS: [(&str, StepEvent, &str); 9] = [
    ("read", StepEvent::Read, "read"),
    ("plan", StepEvent::Plan, "plan"),
    ("planned", StepEvent::Written, "plan_ready"),
    ("build", StepEvent::BuildIt, "build"),
    ("test", StepEvent::Test, "test"),
    ("pr", StepEvent::PrOpened, "pr"),
    ("done", StepEvent::Delivered, "moving_jira"),
    ("local", StepEvent::ByHand, "local"),
    ("worked", StepEvent::Worked, "moving_jira"),
];
const LONGEST_REPLY: usize = 2000;

const QUESTION_USAGE: &str = "usage: ticket-workflow question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>] | ticket-workflow question <KEY> --for <role> --file <json> [--pr <repo>#<PR>] --note (--note goes last; a note blocks nothing)";

pub struct Words<'a> {
    pub session: &'a str,
    pub key: &'a str,
}

#[derive(Clone, Copy)]
pub struct StepSaid<'a> {
    pub word: &'a str,
    pub words: Option<&'a str>,
}

impl Words<'_> {
    fn by(&self) -> Who<'_> {
        Who::Session(if self.session.is_empty() {
            "cli"
        } else {
            self.session
        })
    }

    pub fn step(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        said: StepSaid<'_>,
        jira: Result<&dyn TicketBoard, SignedOut>,
        now: i64,
    ) -> Result<String, Error> {
        let StepSaid { word, words } = said;
        if word != "done" {
            if words.is_some() {
                return Err(Error::Refused("--words goes with `step <KEY> done`".into()));
            }
            return self.step_to(reg, conn, run, word, now);
        }
        DoneWords {
            state_dir: run.state_dir,
            board: jira,
            key: self.key,
        }
        .with(conn, words, |conn| self.step_to(reg, conn, run, word, now))
    }

    pub fn waits_for(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        siblings: &[&str],
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        if siblings.is_empty() {
            return Err(Error::Usage(
                "usage: ticket-workflow step <KEY> waits-for <SIBLING>...",
            ));
        }
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let children = Children::of(&rows);
        let own = children
            .row(key)
            .filter(|row| row["subtask"] == true)
            .ok_or_else(|| Error::Refused(format!("{key} is not a subtask of a story")))?;
        let parent = prw_store::claimed::story_in(own)
            .filter(|one| !one.is_empty())
            .ok_or_else(|| Error::Refused(format!("{key} has no parent story")))?;
        let steps = Ticket::with_steps(conn, &rows);
        let mut seen = HashSet::new();
        for sib in siblings {
            if *sib == key {
                return Err(Error::Refused(format!("{key} cannot wait for itself")));
            }
            if !seen.insert(*sib) {
                return Err(Error::Refused(format!("duplicate sibling {sib}")));
            }
            let Some(sib_row) = children.row(sib).filter(|row| {
                row["subtask"] == true && prw_store::claimed::story_in(row) == Some(parent)
            }) else {
                return Err(Error::Refused(format!(
                    "{sib} is not a subtask of {parent}"
                )));
            };
            if read::done(sib_row)
                || steps
                    .get(*sib)
                    .is_some_and(|ticket| ENDED.contains(&ticket.id()))
            {
                return Err(Error::Refused(format!("{sib} is already done")));
            }
        }
        let needs = Needs::of(conn, &rows);
        if needs.would_cycle(key, siblings) {
            return Err(Error::Refused(format!(
                "{key} waiting for {} would create a cycle",
                siblings.join(", ")
            )));
        }
        let why = format!("waits for {}", siblings.join(", "));
        let ticket = Ticket::of(conn, key);
        let at = ticket.kept_state().map(String::from);
        ticket
            .advance(conn, reg, StepEvent::Defer, &why, self.by(), now)
            .map_err(|why| match at.as_deref() {
                Some(from) if !why.to_string().contains("is in ") => Error::Refused(format!(
                    "{key} is in {from}: waits-for is not a step from there ({why})"
                )),
                _ => why,
            })?;
        Triage::add_after(conn, key, siblings, now);
        self.finish_sessions(conn, run, "deferred", now)?;
        Ok(format!("{key}: waits for {}", siblings.join(", ")))
    }

    fn finish_sessions(
        &self,
        conn: &mut Db,
        run: &TicketRun<'_>,
        outcome: &str,
        now: i64,
    ) -> Result<(), Error> {
        let end = End::of(run.state_dir, run.sessions, run.programs);
        for record in Ticket::of(conn, self.key).sessions(conn)? {
            if record.id.as_str() == self.session {
                keep::Keep::on(conn).put_done(
                    self.key,
                    record.id.as_str(),
                    outcome,
                    true,
                    now.max(record.began),
                )?;
            } else {
                end.close(conn, &record).map_err(Error::Sessions)?;
            }
        }
        Ok(())
    }

    fn step_to(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        word: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        if word == "pr" && Ticket::of(conn, key).kept_state() != Some("pr") {
            let repo = Work::of(conn, key)
                .map(|here| here.repo)
                .unwrap_or_default();
            if FirstPr::open_one(conn, key, &repo).is_none() {
                return Err(Error::Refused(format!(
                    "{key}: no PR is open; `ticket-workflow pr-staged` opens it and moves the step"
                )));
            }
        }
        if word == "worked" {
            return self.worked(reg, conn, run, now);
        }
        let by_hand = word == "done"
            && Ticket::of(conn, key).kept_state() == Some("finishing")
            && Steps::of(run.state_dir, conn, key).hand().is_some();
        if !by_hand {
            let line = self.reached(reg, conn, word, now)?;
            if word == "done" {
                self.finish_sessions(conn, run, "done", now)?;
                return Ok(line);
            }
            if word != "planned" {
                return Ok(line);
            }
            return self.planned(reg, conn, run, line, now);
        }
        self.reached(reg, conn, "local", now)?;
        self.finish_sessions(conn, run, "done", now)?;
        Ok(format!(
            "{key}: step done; a part by hand is left, so a Local work session does it next"
        ))
    }

    fn planned(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        line: String,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        Steps::undone(conn, key)?;
        let no_code = Steps::of(run.state_dir, conn, key).yours_only();
        if !no_code || Claims::held(conn, key).is_some() {
            return Ok(line);
        }
        self.reached(reg, conn, "local", now)?;
        Ok(format!(
            "{line}; its plan has no step for an agent, so a Local work session does it next"
        ))
    }

    fn worked(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        now: i64,
    ) -> Result<String, Error> {
        let Self { session, key } = *self;
        let local = LocalWork::read(run.state_dir, key)
            .map_err(|why| Error::Refused(format!("{key}: write $WORK/local.json first: {why}")))?;
        if let Some(part) = local.failed() {
            return Ok(format!("{key}: stays at Local work: {} failed", part.what));
        }
        let line = self.reached(reg, conn, "worked", now)?;
        self.finish_sessions(conn, run, "worked", now)?;
        let Some(yours) = local.yours() else {
            return Ok(line);
        };
        let by = if session.is_empty() { "cli" } else { session };
        let own = run
            .claims()
            .own(reg, conn, key, by, &yours, now)
            .unwrap_or_else(|refused| refused.to_string());
        Ok(format!("{line}\n{own}"))
    }

    pub(crate) fn reached(
        &self,
        reg: &Registry,
        conn: &mut Db,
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
        if at.as_deref() == Some(target)
            || (word == "done" && matches!(at.as_deref(), Some("your_call" | "done")))
        {
            return Ok(format!("{key}: step {word}"));
        }
        let event = if word == "done" && at.as_deref() == Some("over") {
            if !TicketPrs::read(conn).delivered_in_round(conn, key) {
                return Err(Error::Refused(format!(
                    "{key} is in over: no PR of it merged, so done does not apply"
                )));
            }
            StepEvent::FinishedLate
        } else {
            *event
        };
        let why = format!("its session reports {word}");
        ticket
            .advance(conn, reg, event, &why, self.by(), now)
            .map_err(|why| match at.as_deref() {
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

    pub fn ask(
        &self,
        reg: &Registry,
        conn: &mut Db,
        text: &str,
        questions: &[Value],
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        if text.trim().is_empty() {
            return Err(Error::Usage(
                "usage: ticket-workflow ask <KEY> \"<question>\"",
            ));
        }
        if Question::asked(conn, key).is_some() {
            return Err(Error::Refused(format!(
                "{key} has a question open: take it back with `ticket-workflow unask` first"
            )));
        }
        if Question::of(conn, key).state() == Some(Question::Asked) {
            Question::close(reg, conn, key, Who::App, now)?;
        }
        Question::advance(reg, conn, key, QuestionEvent::Ask, self.by(), now)?;
        keep::Keep::on(conn).note_put(Question::ASKED, key, text.trim())?;
        keep::Keep::on(conn).note_del(Question::REPLY, key)?;
        crate::round::Round::keep(conn, key, text.trim(), questions)?;
        Mirror { key, now }.show(conn, "ask", text.trim(), "session", json!({}));
        crate::round::Round::mirror(conn, key, now);
        Ok(format!(
            "{key}: asked; wait for the answer, PR Watch brings it"
        ))
    }

    pub fn ask_again(
        &self,
        reg: &Registry,
        conn: &mut Db,
        reply: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let reply = reply.trim();
        if reply.is_empty() {
            return Err(Error::Usage(
                "usage: ticket-workflow ask <KEY> --again \"<reply>\"",
            ));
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
                "{key}: a step or a new ask came after the answer: ask with `ticket-workflow ask`"
            )));
        }
        Question::advance(reg, conn, key, QuestionEvent::Ask, self.by(), now)?;
        keep::Keep::on(conn).note_put(Question::REPLY, key, reply)?;
        Mirror { key, now }.show(conn, "say", reply, "session", json!({}));
        crate::round::Round::mirror(conn, key, now);
        Ok(format!(
            "{key}: answered and asked again; wait for the answer, PR Watch brings it"
        ))
    }

    pub fn unask(
        &self,
        reg: &Registry,
        conn: &mut Db,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        if why.trim().is_empty() {
            return Err(Error::Usage("usage: ticket-workflow unask <KEY> \"<why>\""));
        }
        if Question::asked(conn, key).is_none() {
            return Err(Error::Refused(format!("{key} has no open question")));
        }
        Question::close(reg, conn, key, self.by(), now)?;
        Mirror { key, now }.show(
            conn,
            "status",
            &format!("It took back its question: {}", why.trim()),
            "app",
            json!({}),
        );
        Ok(format!("{key}: question taken back"))
    }

    pub fn question(
        &self,
        conn: &mut Db,
        given: &[(&str, Option<&str>)],
        note: bool,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let flag = |name: &str| {
            given
                .iter()
                .find_map(|(flag, value)| (*flag == name).then_some(*value).flatten())
        };
        let (Some(role), Some(file)) = (flag("--for"), flag("--file")) else {
            return Err(Error::Usage(QUESTION_USAGE));
        };
        let blocks = match (note, flag("--blocks"), flag("--note")) {
            (false, Some(blocks), None) => blocks,
            (true, None, None) => "",
            _ => return Err(Error::Usage(QUESTION_USAGE)),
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
                note,
            },
            now,
        )?;
        if note {
            return Ok(format!(
                "{key}: note {id} for {role} kept; it blocks nothing: go on with your pick"
            ));
        }
        let blocking = match Question::blocks_text(blocks) {
            "" => "it blocks nothing".to_string(),
            text => format!("it blocks {text}"),
        };
        Ok(format!(
            "{key}: question {id} for {role} kept; {blocking}: go on with the rest"
        ))
    }

    pub fn decided(&self, conn: &mut Db, id: &str, read: &str) -> Result<String, Error> {
        let key = self.key;
        Question::change_one(conn, key, id, |one| one["decided"] = json!(read))?;
        Ok(format!("{key}: kept what you read of {id}"))
    }

    pub fn ticket_needed(
        &self,
        conn: &mut Db,
        what: &str,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        const USAGE: &str =
            "usage: ticket-workflow ticket-needed <KEY> --what \"<one line>\" --why \"<one line>\"";
        let key = self.key;
        let Ok(ticket) = key.parse::<prw_types::TicketKey>() else {
            return Err(Error::Usage(USAGE));
        };
        if what.trim().is_empty() || why.trim().is_empty() {
            return Err(Error::Usage(USAGE));
        }
        let story = Story::of(conn, &ticket).key;
        let (found, again) = Asks::ask(conn, key, story.as_str(), what, why, self.session, now)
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

    pub fn ticket_needed_done(
        &self,
        conn: &mut Db,
        id: &str,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        const USAGE: &str =
            "usage: ticket-workflow ticket-needed-done <KEY> <id> --why \"<one line>\"";
        let Self { session, key } = *self;
        let Ok(ticket) = key.parse::<prw_types::TicketKey>() else {
            return Err(Error::Usage(USAGE));
        };
        if id.is_empty() || why.trim().is_empty() {
            return Err(Error::Usage(USAGE));
        }
        let story = Story::of(conn, &ticket).key;
        Asks::withdraw(conn, id, story.as_str(), why, session, now).map_err(|wrong| {
            Error::Refused(format!("{wrong}\n{}", Asks::waiting(conn, story.as_str())))
        })?;
        Mirror { key, now }.show(
            conn,
            "status",
            &format!("It took back its ask for a ticket: {}", why.trim()),
            "app",
            json!({}),
        );
        Ok(format!("{key}: ask {id} closed; it left My tickets."))
    }

    pub fn move_check(&self, state_dir: &StateDir, conn: &Db, name: &str) -> Result<Work, Error> {
        let key = self.key;
        let now = Work::of(conn, key).ok_or_else(|| Error::NoSessionWorks(key.to_string()))?;
        let watched: Vec<String> = Settings::of(state_dir)
            .watched()
            .into_iter()
            .map(|repo| repo.name.to_string())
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

    pub fn moved_line(name: &str) -> String {
        format!("Moved to {name}: its session starts there.")
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
