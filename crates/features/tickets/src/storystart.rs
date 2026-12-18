use crate::read::Read;
use crate::Error;
use std::collections::HashMap;
use std::sync::Arc;

use prw_core::state::State;
use prw_core::table::Who;
use prw_sessions::lane::Lane;
use prw_store::registry::Registry;
use prw_store::store::Db;
use serde_json::{json, Value};

use crate::auto::ordinal;
use crate::autofix::AutoFix;
use crate::button::Button;
use crate::children::Children;
use crate::order::{Needs, ENDED};
use crate::prs::TicketPrs;
use crate::steps::Steps;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::{event, read};

const RUNNING: [&str; 4] = ["read", "plan", "build", "test"];

fn live<'a>(children: &Children<'a>, needs: &Needs, story: &str) -> Vec<&'a str> {
    needs
        .turns(children, story)
        .into_iter()
        .filter(|key| children.row(key).is_some_and(|row| !read::done(row)))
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
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Arc<Registry>,
    pub now: i64,
}

impl StoryStart<'_> {
    pub fn start_in(
        &self,
        lane: &impl Lane,
        key: &str,
        version: &Value,
        full: Option<bool>,
    ) -> Result<String, Error> {
        let Self { run, reg, now } = *self;
        let first = lane.read(|conn| {
            let data = Read::kept(conn);
            let rows = read::all(&data);
            let children = Children::of(&rows);
            if children.under(key).is_empty() {
                return Ok::<_, Error>(None);
            }
            let needs = Needs::of(conn, &rows);
            let steps = Ticket::with_steps(conn, &rows);
            let open: Vec<String> = open(&steps, &live(&children, &needs, key))
                .into_iter()
                .map(String::from)
                .collect();
            let waiting: Vec<String> = open
                .iter()
                .skip(1)
                .filter(|one| !steps.contains_key(one.as_str()))
                .cloned()
                .collect();
            if open.is_empty() {
                return Err(Error::Refused(format!(
                    "{key}: no subtask of yours is open"
                )));
            }
            Ok(Some((open[0].clone(), waiting)))
        })??;
        let Some((first, waiting)) = first else {
            let said = run.start_by_in(reg, lane, key, version, Who::You, now)?;
            self.chosen(lane, key, full)?;
            return Ok(said);
        };
        let said = run.start_by_in(reg, lane, &first, &Value::Null, Who::You, now)?;
        self.chosen(lane, &first, full)?;
        if !waiting.is_empty() {
            let shared = Arc::clone(reg);
            lane.write(move |conn| {
                for later in &waiting {
                    Ticket::of(conn, later).wait(conn, &shared, now);
                }
            })?;
        }
        Ok(said)
    }

    fn chosen(&self, lane: &impl Lane, key: &str, full: Option<bool>) -> Result<(), Error> {
        let (state_dir, own) = (self.run.state_dir.clone(), key.to_string());
        lane.write(move |conn| {
            AutoFix {
                state_dir: &state_dir,
            }
            .start_choice(conn, &own, full)
        })?
    }

    pub fn stop_in(&self, lane: &impl Lane, key: &str, version: &Value) -> Result<String, Error> {
        let Self { run, reg, now } = *self;
        let turns: Vec<String> = lane.read(|conn| {
            let data = Read::kept(conn);
            let rows = read::all(&data);
            Needs::of(conn, &rows)
                .turns(&Children::of(&rows), key)
                .into_iter()
                .map(String::from)
                .collect()
        })?;
        if turns.is_empty() {
            return run.stop_in(reg, lane, key, version, now);
        }
        let mut stopped = 0;
        for sub in turns {
            let ticket = lane.read(|conn| Ticket::of(conn, &sub))?;
            if RUNNING.contains(&ticket.id()) {
                run.stop_in(reg, lane, &sub, &Value::Null, now)?;
            } else if ticket.id() == "waits" {
                lane.write(move |conn| ticket.forget(conn))??;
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

    pub fn build_it_in(
        &self,
        lane: &impl Lane,
        key: &str,
        version: &Value,
    ) -> Result<String, Error> {
        let Self { run, reg, now } = *self;
        let pinned = lane.read(|conn| {
            let ticket = Ticket::of(conn, key);
            if !ticket.takes(reg, event::StepEvent::BuildIt, Who::You) {
                let at = ticket.step().map_or("not started", |step| step.def().word);
                return Err(Error::Refused(format!(
                    "{key} is {at}: Build it takes a plan that is ready"
                )));
            }
            Steps::builds(run.state_dir, conn, key)?;
            ticket.pinned(version)
        })??;
        let (own, shared) = (key.to_string(), Arc::clone(reg));
        lane.write(move |conn| {
            Ticket::of(conn, &own).move_as(
                conn,
                &shared,
                event::StepEvent::BuildIt,
                Who::You,
                pinned,
                now,
            )
        })??;
        run.build_session_in(lane, key)
    }

    pub(crate) fn shown(
        conn: &Db,
        prs: &TicketPrs,
        children: &Children,
        steps: &HashMap<String, Ticket>,
        needs: &Needs,
        story: &str,
        lines: &mut HashMap<String, Value>,
    ) {
        let live = live(children, needs, story);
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
            children.row(key).is_some_and(|row| {
                row["category"] == read::TODO || row["category"] == read::PROGRESS
            }) && step_of(steps, key).is_none()
                && Button { conn, key }.nobody(prs, prs.has_any(key))
        };
        let story_open = children.row(story).is_some_and(|row| !read::done(row));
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
