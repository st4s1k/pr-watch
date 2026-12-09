use crate::read::Read;
use crate::Error;
use std::collections::HashMap;

use prw_core::branches::Branches;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::state::State;
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::TicketBoard;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::auto::ordinal;
use crate::autofix::AutoFix;
use crate::button::Button;
use crate::order::{Needs, ENDED};
use crate::prs::Pr;
use crate::steps::Steps;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::{event, read};

const RUNNING: [&str; 4] = ["read", "plan", "build", "test"];

fn row_of<'a>(rows: &[&'a Value], key: &str) -> Option<&'a Value> {
    rows.iter().copied().find(|row| row["key"] == key)
}

fn live<'a>(rows: &[&'a Value], needs: &Needs, story: &str) -> Vec<&'a str> {
    needs
        .turns(rows, story)
        .into_iter()
        .filter(|key| row_of(rows, key).is_some_and(|row| !read::done(row)))
        .collect()
}

fn open<'a>(steps: &HashMap<String, Ticket>, live: &[&'a str]) -> Vec<&'a str> {
    live.iter()
        .copied()
        .filter(|key| !steps.get(*key).is_some_and(|one| ENDED.contains(&one.id())))
        .collect()
}

fn step_of<'a>(steps: &'a HashMap<String, Ticket>, key: &str) -> Option<&'a str> {
    steps.get(key).map(Ticket::id)
}

pub struct StoryStart<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn Branches>,
    pub reads: Option<&'a dyn GitHost>,
    pub reg: &'a Registry,
    pub now: i64,
}

impl StoryStart<'_> {
    fn runner(&self) -> TicketRun<'_> {
        TicketRun {
            state_dir: self.state_dir,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            jira: self.jira,
            git: self.git,
            branches: self.branches,
            reads: self.reads,
        }
    }

    pub fn start(
        &self,
        conn: &mut Connection,
        key: &str,
        version: &Value,
        full: Option<bool>,
    ) -> Result<String, Error> {
        let Self {
            state_dir,
            reg,
            now,
            ..
        } = *self;
        let run = self.runner();
        let auto = AutoFix { state_dir };
        let data = Read::kept(conn);
        let rows = read::all(&data);
        if !rows.iter().any(|row| row["parent"]["key"] == key) {
            let said = run.start(reg, conn, key, version, now)?;
            auto.start_choice(conn, key, full)?;
            return Ok(said);
        }
        let needs = Needs::of(conn, &rows);
        let steps = Ticket::with_steps(conn, &rows);
        let open = open(&steps, &live(&rows, &needs, key));
        let Some(first) = open.first() else {
            return Err(Error::Refused(format!(
                "{key}: no subtask of yours is open"
            )));
        };
        let said = run.start_by(reg, conn, first, &Value::Null, Who::You, now)?;
        auto.start_choice(conn, first, full)?;
        for later in open.iter().skip(1).filter(|one| !steps.contains_key(**one)) {
            Ticket::of(conn, later).wait(conn, reg, now);
        }
        Ok(said)
    }

    pub fn stop(&self, conn: &mut Connection, key: &str, version: &Value) -> Result<String, Error> {
        let Self { reg, now, .. } = *self;
        let run = self.runner();
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let turns = Needs::of(conn, &rows).turns(&rows, key);
        if turns.is_empty() {
            return run.stop(reg, conn, key, version, now);
        }
        let mut stopped = 0;
        for sub in turns {
            let ticket = Ticket::of(conn, sub);
            if RUNNING.contains(&ticket.id()) {
                run.stop(reg, conn, sub, &Value::Null, now)?;
            } else if ticket.id() == "waits" {
                ticket.forget(conn)?;
            } else {
                continue;
            }
            stopped += 1;
        }
        if stopped == 0 {
            return Err(Error::Refused(format!("{key}: nothing of it runs")));
        }
        Ok(format!("{key}: stopped, {stopped} subtask(s)"))
    }

    pub fn build_it(
        &self,
        conn: &mut Connection,
        key: &str,
        version: &Value,
    ) -> Result<String, Error> {
        let Self { reg, now, .. } = *self;
        let ticket = Ticket::of(conn, key);
        if !ticket.takes(reg, event::StepEvent::BuildIt, Who::You) {
            let at = ticket.step().map_or("not started", |step| step.def().word);
            return Err(Error::Refused(format!(
                "{key} is {at}: Build it takes a plan that is ready"
            )));
        }
        Steps::builds(self.state_dir, conn, key)?;
        ticket.press((conn, reg), event::StepEvent::BuildIt, version, now)?;
        self.runner().build_session(conn, key)
    }

    pub(crate) fn shown(
        conn: &Connection,
        rows: &[&Value],
        steps: &HashMap<String, Ticket>,
        needs: &Needs,
        story: &str,
        lines: &mut HashMap<String, Value>,
    ) {
        let live = live(rows, needs, story);
        let open = open(steps, &live);
        let first = open.first().copied();
        let waiting_on_first = first.is_some_and(|first| step_of(steps, first).is_some());
        for (at, key) in open.iter().enumerate() {
            let next = waiting_on_first && at == 1;
            let before = at.checked_sub(1).map(|before| open[before]);
            if let Some(line) = lines.get_mut(*key) {
                line["turn"] = turn(at + 1, step_of(steps, key), next, before);
            }
        }
        let Some(head) = lines.get_mut(story) else {
            return;
        };
        if live
            .iter()
            .any(|key| step_of(steps, key).is_some_and(|step| RUNNING.contains(&step)))
        {
            head["stop"] = json!(true);
        }
        let startable = |key: &str| {
            row_of(rows, key).is_some_and(|row| {
                row["category"] == read::TODO || row["category"] == read::PROGRESS
            }) && step_of(steps, key).is_none()
                && Button { conn, key }.nobody(Pr::has_any(conn, key))
        };
        let story_open = row_of(rows, story).is_some_and(|row| !read::done(row));
        if story_open && first.is_some_and(startable) {
            head["button"] = Button::labeled("Start");
        }
    }
}

pub fn turn(place: usize, step: Option<&str>, next: bool, before: Option<&str>) -> Value {
    let after = before.unwrap_or("");
    match step {
        None if place == 1 => json!({"place": "1st", "text": "Starts first, with the story"}),
        Some("waits") if next => {
            json!({"place": "next", "text": format!("Starts when {after}'s PR opens")})
        }
        None | Some("waits") => {
            json!({"place": ordinal(place), "text": format!("Waits for {after}")})
        }
        Some(_) => json!({"place": ordinal(place), "text": ""}),
    }
}

#[cfg(test)]
#[path = "tests/storystart.rs"]
mod tests;
