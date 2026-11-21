//! A ticket's step, moved by the check. Each check sends every ticket its whole picture (its PRs' kept states, Jira's
//! status, its subtasks), and the step table picks the move: the last PR merged is finishing, every PR closed is over,
//! Jira Done with no PR open is done, a reassignment is Not yours, an own task with an open PR of yours is given back
//! (`owndone`), and a subtask that waited for a sibling goes to plan once the sibling is done or over. A ticket's session stays open while its PR is open; moving to finishing tells it
//! to finish (a session that ended is taken up again with its memory), and `stay.rs` ends it once the merge is old
//! enough. A merged and delivered ticket goes on to Moving in Jira (`moves.rs`). Nothing here writes to Jira or GitHub.

use prw_core::door::Moved;
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use serde_json::Value;

use crate::claims::Claims;
use crate::event::StepEvent;
use crate::order::Needs;
use crate::prs::Pr;
use crate::read;
use crate::reopen::Reopen;
use crate::step::{Step, DELIVERED_FACTS};
use crate::ticket::Ticket;

pub const TABLE: &str = "step";
const BY: Who = Who::Check;

/// What a ticket's picture holds for its step.
pub struct Facts<'a> {
    pub mine: bool,
    /// Jira says Done.
    pub done: bool,
    pub prs: &'a [Pr],
    /// The sibling a subtask waits for, if one is not done or over yet.
    pub blocker: Option<&'a str>,
    /// You claimed the ticket or its story: PR Watch takes it on again only when you let go.
    pub claimed: bool,
    /// What shows that someone, not PR Watch, is on the ticket (`Ticket::found`); read only where it decides.
    pub on_it: Option<String>,
    /// Jira's status is back before its delivered categories ("Jira says Reopened: back to Plan"): a done ticket goes
    /// back to Plan. None while Jira still says delivered or done.
    pub reopened: Option<String>,
    /// A reopen kept a fix branch for the ticket and its fix goes on (a session or a PR, not `Reopen::waits`): "Jira
    /// says Done" does not end a step before the PR.
    pub fixing: bool,
    /// Settings › Tickets › Finish in Jira is on: a session finishes the delivery. Off, nothing is owed at finishing.
    pub finishes: bool,
}

impl Facts<'_> {
    /// The move the picture asks of the step table in `step`: (event, why), or none.
    pub fn event(&self, step: Step) -> Option<(StepEvent, &str)> {
        if step == Step::Done {
            return self
                .reopened
                .as_deref()
                .filter(|_| self.mine)
                .map(|why| (StepEvent::Reopened, why));
        }
        let ended = !self.prs.is_empty() && self.prs.iter().all(|pr| !pr.open());
        if self.done && !self.fixing && step != Step::Done && !Step::AFTER_PR.contains(&step) {
            return Some((StepEvent::AllMerged, "Jira says Done"));
        }
        // Moving in Jira ends only by its own check (the moves it owes are met) or Not now, never by Jira's Done
        if Step::AFTER_PR.contains(&step) && step != Step::MovingJira && ended {
            if self.done {
                return Some((StepEvent::AllMerged, "Jira says Done and no PR is open"));
            }
            let merged = self.prs.iter().any(|pr| pr.merged);
            match (step, merged) {
                (Step::Pr, true) => return Some((StepEvent::Merged, "its last PR merged")),
                (Step::Pr, false) => return Some((StepEvent::PrClosed, "its last PR closed")),
                _ => {}
            }
        }
        if step == Step::Finishing && !self.finishes {
            return Some((
                StepEvent::Delivered,
                "Finish in Jira is off: nothing is owed",
            ));
        }
        if !self.mine && Step::WORKING.contains(&step) {
            return Some((StepEvent::Reassigned, "it is not yours in Jira any more"));
        }
        if step == Step::NotYours && self.mine && !self.claimed && self.on_it.is_none() {
            return Some((StepEvent::BackOnIt, "it is yours in Jira again"));
        }
        if step == Step::Waits && self.blocker.is_none() && !self.claimed {
            return Some(match &self.on_it {
                Some(line) => (StepEvent::OnIt, line.as_str()),
                None => (StepEvent::SiblingDone, "its sibling is done or over"),
            });
        }
        None
    }
}

/// The check's step moves: each ticket of the read is sent its picture.
pub struct Flow<'a> {
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
}

impl Flow<'_> {
    /// What a row says of a reopen: Jira's status is in no category a delivered ticket has ("Jira says Reopened: back to
    /// Plan"); none while Jira says Done or In Progress (Ready to Test and Pending are In Progress).
    fn reopened(row: &Value) -> Option<String> {
        let category = row["category"].as_str().filter(|word| !word.is_empty())?;
        (!DELIVERED_FACTS.contains(&category)).then(|| {
            format!(
                "Jira says {}: back to Plan",
                row["status"].as_str().unwrap_or("it is open again")
            )
        })
    }

    /// One pass over the rows: each ticket with a kept step is sent its picture. `siblings` picks the moves of the
    /// waiting subtasks, which read the steps the first pass left.
    fn pass(&self, conn: &mut Connection, rows: &[&Value], siblings: bool) -> Vec<String> {
        let Self {
            state_dir,
            reg,
            now,
        } = *self;
        let steps = Ticket::with_steps(conn, rows);
        let needs = Needs::of(conn, rows);
        let prs = Pr::by_ticket(conn);
        let finishes = Ticket::finishes(state_dir);
        let mut lines = Vec::new();
        for row in rows {
            let key = row["key"].as_str().unwrap_or("");
            let Some(ticket) = steps.get(key) else {
                continue;
            };
            let mut facts = Facts {
                mine: row["mine"] == true,
                done: read::done(row),
                prs: prs.get(key).map_or(&[], Vec::as_slice),
                blocker: needs.blocker(rows, &steps, key),
                claimed: Claims::held(conn, key).is_some(),
                on_it: None,
                reopened: Self::reopened(row),
                fixing: false,
                finishes,
            };
            let Some(step) = ticket.step() else {
                continue;
            };
            if step != Step::Done {
                let fixing = Reopen::fixing(conn, key);
                // a fix that waits for Start, with no session and no PR, ends when Jira says Done again
                facts.fixing = fixing && !Reopen { state_dir, key }.waits(conn);
            }
            let free = step == Step::NotYours || (step == Step::Waits && facts.blocker.is_none());
            if free && facts.mine && !facts.claimed && !facts.done {
                match ticket.found(state_dir, conn, true) {
                    Ok(found) => facts.on_it = found,
                    Err(why) => {
                        lines.push(format!("{key}: stays where it is: {why}"));
                        continue;
                    }
                }
            }
            let Some((event, why)) = facts
                .event(step)
                .filter(|(event, _)| (*event == StepEvent::SiblingDone) == siblings)
            else {
                continue;
            };
            match ticket.advance((conn, reg), (event, why), BY, now) {
                Ok(Moved::Moved { from, to, .. }) => {
                    let line = format!("{key}: {from} → {to}: {why}");
                    log::action(&line);
                    lines.push(line);
                    match to.as_str() {
                        "finishing" => lines.extend(Ticket::tell_to_finish(conn, state_dir, key)),
                        "plan" if event == StepEvent::Reopened => lines.extend(
                            Reopen { state_dir, key }
                                .keep_branch(conn)
                                .err()
                                .map(|why| format!("{key}: its fix branch was not kept: {why}")),
                        ),
                        "plan" => {
                            lines.push(ticket.begin_plan(state_dir, conn, row).unwrap_or_else(
                                |why| format!("{key}: its plan did not start: {why}"),
                            ))
                        }
                        _ => {}
                    }
                }
                Ok(Moved::Same { .. }) => {}
                Err(why) => lines.push(format!("{key}: {why}")),
            }
        }
        lines
    }

    /// The check's turn: the own tasks with an open PR of yours end, every ticket of the read is sent its picture, then
    /// the sessions of the merged tickets that stayed open long enough end.
    pub fn follow(&self, conn: &mut Connection, data: &Value) -> Vec<String> {
        let Self {
            state_dir,
            reg,
            now,
        } = *self;
        let rows = read::all(data);
        let mut lines = crate::owndone::OwnDone {
            state_dir,
            reg,
            rows: &rows,
            now,
        }
        .run(conn);
        lines.extend(self.pass(conn, &rows, false));
        lines.extend(self.pass(conn, &rows, true));
        lines.extend(crate::stay::Stay { state_dir, now }.run(conn, &rows));
        lines.extend(crate::autofix::AutoFix { state_dir }.switches(conn));
        lines.extend(crate::cleanup::Cleanup { state_dir }.run(conn, &rows));
        lines
    }
}

#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
