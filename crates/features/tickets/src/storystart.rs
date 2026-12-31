use crate::read::Read;
use crate::Error;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use prw_answers::tickets::TicketRow;
use prw_core::table::Who;
use prw_sessions::lane::Lane;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::StateVersion;

use crate::autofix::AutoFix;
use crate::buildstart::BuildStart;
use crate::button::Button;
use crate::children::Children;
use crate::order::Needs;
use crate::prs::TicketPrs;
use crate::read;
use crate::rules::storystart::{
    ChildCategory, NotStopped, StopSubtask, StoryChild, StoryPlan, StoryStartChoice,
};
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::typed::Typed;
use crate::unblockpress::UnblockPress;

pub struct StoryStart<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Arc<Registry>,
    pub now: i64,
}

impl StoryStart<'_> {
    fn blocked_in_turns<'a>(keys: &[&'a str], children: &Children<'a>) -> HashSet<&'a str> {
        let mut unblocked = HashSet::new();
        loop {
            let before = unblocked.len();
            for &key in keys {
                if unblocked.contains(key) {
                    continue;
                }
                let open = children.row(key).is_some_and(|row| {
                    !read::held_in_jira(row)
                        && read::blockers(row).all(|blocker| {
                            unblocked.contains(blocker)
                                || children.row(blocker).is_some_and(read::done)
                        })
                });
                if open {
                    unblocked.insert(key);
                }
            }
            if unblocked.len() == before {
                break;
            }
        }
        keys.iter()
            .copied()
            .filter(|key| !unblocked.contains(key))
            .collect()
    }

    fn child_snapshots<'a>(
        keys: &[&'a str],
        children: &Children<'a>,
        steps: &'a HashMap<String, Ticket>,
        nobody: impl Fn(&str) -> bool,
    ) -> Vec<StoryChild<'a>> {
        let blocked = Self::blocked_in_turns(keys, children);
        keys.iter()
            .copied()
            .map(|key| StoryChild {
                key,
                category: children.row(key).map_or(ChildCategory::Other, |row| {
                    if read::done(row) {
                        ChildCategory::Done
                    } else if row["category"] == read::TODO || row["category"] == read::PROGRESS {
                        ChildCategory::Startable
                    } else {
                        ChildCategory::Other
                    }
                }),
                blocked: blocked.contains(key),
                step_id: steps.get(key).map(Ticket::id),
                nobody: nobody(key),
            })
            .collect()
    }

    pub fn start_in(
        &self,
        lane: &impl Lane,
        key: &str,
        version: Option<StateVersion>,
        full: Option<bool>,
    ) -> Result<String, Error> {
        let Self { run, reg, now } = *self;
        let choice = lane.read(|conn| {
            let data = Read::kept(conn);
            let rows = read::all(&data);
            let children = Children::of(&rows);
            let under = children.under(key);
            if under.is_empty() {
                return Ok::<_, Error>(StoryStartChoice::LoneTicket);
            }
            let needs = Needs::of(conn, &rows);
            let steps = Ticket::with_steps(conn, &rows);
            let turns = needs.turns(&children, key);
            let snapshots = Self::child_snapshots(&turns, &children, &steps, |_| false);
            let choice = StoryPlan::start_choice(true, &turns, &snapshots);
            if choice == StoryStartChoice::NoOpenSubtask {
                return Err(Error::Refused(format!(
                    "{key}: no subtask of yours is open"
                )));
            }
            Ok(choice)
        })??;
        let (first, waiting) = match choice {
            StoryStartChoice::LoneTicket | StoryStartChoice::NoOpenSubtask => {
                let said = run.start_by_in(reg, lane, key, version, Who::You, now)?;
                self.chosen(lane, key, full)?;
                self.unflag(lane, key);
                return Ok(said);
            }
            StoryStartChoice::FirstAndWaiting { first, waiting } => (first, waiting),
        };
        let said = run.start_by_in(reg, lane, &first, None, Who::You, now)?;
        self.chosen(lane, &first, full)?;
        self.unflag(lane, &first);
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

    fn unflag(&self, lane: &impl Lane, started: &str) {
        let data = match lane.read(Read::kept) {
            Ok(data) => data,
            Err(why) => {
                prw_core::log::action(&format!("{started}: Flagged not checked on start: {why}"));
                return;
            }
        };
        let rows = read::all(&data);
        let press = UnblockPress {
            board: self.run.jira,
        };
        let own = rows.iter().find(|row| row["key"] == started);
        let story = own.and_then(|row| prw_store::claimed::story_in(row));
        let story = story.and_then(|key| rows.iter().find(|row| row["key"] == key));
        for row in own.into_iter().chain(story) {
            press.unflag_free(row);
        }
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

    pub fn stop_in(
        &self,
        lane: &impl Lane,
        key: &str,
        version: Option<StateVersion>,
    ) -> Result<String, Error> {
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
        let mut left = Vec::new();
        for sub in turns {
            match self.stop_subtask(lane, &sub) {
                Ok(true) => stopped += 1,
                Ok(false) => {}
                Err(why) => left.push(NotStopped {
                    key: sub,
                    why: why.to_string(),
                }),
            }
        }
        if !left.is_empty() {
            return Err(Error::Refused(StoryPlan::stop_reply_partly(
                key, stopped, &left,
            )));
        }
        StoryPlan::stop_reply(key, stopped)
            .ok_or_else(|| Error::Refused(format!("{key}: nothing of it runs")))
    }

    fn stop_subtask(&self, lane: &impl Lane, key: &str) -> Result<bool, Error> {
        let ticket = lane.read(|conn| Ticket::of(conn, key))?;
        match StoryPlan::stop_action(ticket.id()) {
            StopSubtask::StopSession => {
                self.run.stop_in(self.reg, lane, key, None, self.now)?;
                Ok(true)
            }
            StopSubtask::ForgetWait => {
                lane.write(move |conn| ticket.forget(conn))??;
                Ok(true)
            }
            StopSubtask::Skip => Ok(false),
        }
    }

    pub fn build_it_in(
        &self,
        lane: &impl Lane,
        key: &str,
        version: Option<StateVersion>,
    ) -> Result<String, Error> {
        BuildStart {
            run: self.run,
            reg: self.reg,
            key,
            who: Who::You,
            version,
            why: "pressed on My tickets",
            now: self.now,
        }
        .start_in(lane)
    }

    pub(crate) fn shown(
        conn: &Db,
        prs: &TicketPrs,
        children: &Children,
        steps: &HashMap<String, Ticket>,
        needs: &Needs,
        story: &str,
        lines: &mut HashMap<String, TicketRow>,
    ) {
        let turns = needs.turns(children, story);
        let snapshots = Self::child_snapshots(&turns, children, steps, |key| {
            Button { conn, key }.nobody(prs, prs.has_any(key))
        });
        let story_done = children.row(story).is_none_or(read::done);
        let began = Self::story_began(conn, prs, children, steps, story);
        let shown = StoryPlan::shown(story_done, began, &turns, &snapshots);
        for item in shown.turns {
            if let Some(line) = lines.get_mut(&item.key) {
                line.turn = Some(item.turn);
            }
        }
        let Some(head) = lines.get_mut(story) else {
            return;
        };
        if shown.stop {
            head.stop = true;
        }
        if let Some(start) = &shown.start_button {
            head.button = Some(Typed::of(Button::story_start(start)));
        }
    }

    fn story_began(
        conn: &Db,
        prs: &TicketPrs,
        children: &Children,
        steps: &HashMap<String, Ticket>,
        story: &str,
    ) -> bool {
        steps.contains_key(story)
            || prs.has_any(story)
            || !Button { conn, key: story }.no_session()
            || children.under(story).iter().any(|sub| {
                let key = sub["key"].as_str().unwrap_or("");
                read::done(sub)
                    || sub["category"] == read::PROGRESS
                    || steps.get(key).is_some_and(|step| step.id() != "waits")
                    || !Button { conn, key }.nobody(prs, prs.has_any(key))
            })
    }
}

#[cfg(test)]
#[path = "tests/storystart.rs"]
mod tests;
