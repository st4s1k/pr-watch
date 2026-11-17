//! One Start on the story row (DECISIONS "One Start on the story row starts the story and its subtasks, and leaves the
//! sprint as it is"): it starts the first open subtask by the usual Start checks and lines the later ones up to wait;
//! the chain then goes on by itself, one subtask at a time. Stop on the story ends the chain. The subtask rows show
//! their place in the order, and the story row its Start and Stop.
use crate::read::Read;
use crate::Error;
use std::collections::HashMap;

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use serde_json::{json, Value};

use crate::auto::ordinal;
use crate::autofix::AutoFix;
use crate::button::Button;
use crate::firstpr::FirstPr;
use crate::order::{Needs, ENDED};
use crate::prs::Pr;
use crate::ticket::Ticket;
use crate::work::Work;
use crate::{event, read};

/// The steps a session works in: Stop ends them.
const RUNNING: [&str; 4] = ["read", "plan", "build", "test"];

fn row_of<'a>(rows: &[&'a Value], key: &str) -> Option<&'a Value> {
    rows.iter().copied().find(|row| row["key"] == key)
}

/// The story's subtasks of yours that are not Done in Jira, in the order of their turns.
fn live<'a>(rows: &[&'a Value], needs: &Needs, story: &str) -> Vec<&'a str> {
    needs
        .turns(rows, story)
        .into_iter()
        .filter(|key| row_of(rows, key).is_some_and(|row| !read::done(row)))
        .collect()
}

/// `live`, less the ones whose turn ended (their PR is open, or they are finished).
fn open<'a>(steps: &HashMap<String, Ticket>, live: &[&'a str]) -> Vec<&'a str> {
    live.iter()
        .copied()
        .filter(|key| !steps.get(*key).is_some_and(|one| ENDED.contains(&one.id())))
        .collect()
}

fn step_of<'a>(steps: &'a HashMap<String, Ticket>, key: &str) -> Option<&'a str> {
    steps.get(key).map(Ticket::id)
}

/// Start, Stop and Build it on a ticket or a story, as `reg` and `now` have them.
pub struct StoryStart<'a> {
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
}

impl StoryStart<'_> {
    /// Start on `key`: a story with subtasks of yours starts the first open one and lines the later ones up; any other
    /// ticket starts itself.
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
        } = *self;
        let auto = AutoFix { state_dir };
        let data = Read::kept(conn);
        let rows = read::all(&data);
        if !rows.iter().any(|row| row["parent"]["key"] == key) {
            let said = Ticket::of(conn, key).start(state_dir, reg, conn, version, now)?;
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
        let said =
            Ticket::of(conn, first).start_by(state_dir, reg, conn, &Value::Null, Who::You, now)?;
        auto.start_choice(conn, first, full)?;
        for later in open.iter().skip(1).filter(|one| !steps.contains_key(**one)) {
            Ticket::of(conn, later).wait((conn, reg), now);
        }
        Ok(said)
    }

    /// Stop on `key`: a story's subtasks that run stop, and the ones that wait are let go, so no later subtask starts from
    /// it. Any other ticket stops itself.
    pub fn stop(&self, conn: &mut Connection, key: &str, version: &Value) -> Result<String, Error> {
        let Self {
            state_dir,
            reg,
            now,
        } = *self;
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let turns = Needs::of(conn, &rows).turns(&rows, key);
        if turns.is_empty() {
            return Ticket::of(conn, key).stop(state_dir, reg, conn, version, now);
        }
        let mut stopped = 0;
        for sub in turns {
            let ticket = Ticket::of(conn, sub);
            if RUNNING.contains(&ticket.id()) {
                ticket.stop(state_dir, reg, conn, &Value::Null, now)?;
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

    /// Build it: one move by you with the page's version, then the plan session's conversation goes on as the build.
    pub fn build_it(
        &self,
        conn: &mut Connection,
        key: &str,
        version: &Value,
    ) -> Result<String, Error> {
        let Self {
            state_dir,
            reg,
            now,
        } = *self;
        Ticket::of(conn, key).press((conn, reg), event::StepEvent::BuildIt, version, now)?;
        if let (Some(base), Some(here)) = (FirstPr::base_named(state_dir, key), Work::of(conn, key))
        {
            here.on_base(&base, key);
        }
        Ticket::of(conn, key).build_session(state_dir, conn)
    }

    /// The lines of `story` and of its subtasks of yours as the tab draws them: each open subtask its `turn`; the story its Start
    /// while its first open subtask has no step and nobody is on it, and its Stop while a subtask runs.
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

/// A subtask's place in the order (`place` from 1) and the words for it, `before` the one it follows. `next`: it is
/// the one that starts when the running one's PR opens.
pub fn turn(place: usize, step: Option<&str>, next: bool, before: Option<&str>) -> Value {
    let after = before.unwrap_or("");
    match step {
        None if place == 1 => json!({"place": "1st", "text": "Starts first, with the story"}),
        None => {
            json!({"place": ordinal(place), "text": format!("Waits for {after}")})
        }
        Some("waits") if next => {
            json!({"place": "next", "text": format!("Starts when {after}'s PR opens")})
        }
        Some("waits") => {
            json!({"place": ordinal(place), "text": format!("Waits for {after}")})
        }
        Some(_) => json!({"place": ordinal(place), "text": ""}),
    }
}

#[cfg(test)]
#[path = "tests/storystart.rs"]
mod tests;
