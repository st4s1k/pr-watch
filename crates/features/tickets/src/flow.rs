//! A ticket's step, moved by the check. Each check sends every ticket its whole picture (its PRs' kept states, Jira's
//! status, its subtasks), and the step table picks the move: the last PR merged is finishing, every PR closed is over,
//! Jira Done with no PR open is done, a reassignment is Not yours, an own task with an open PR of yours is given back
//! (`owndone`), and a subtask that waited for a sibling goes to plan once the sibling is done or over. A ticket's session stays open while its PR is open; moving to finishing tells it
//! to finish (a session that ended is taken up again with its memory), and `stay.rs` ends it once the merge is old
//! enough. Nothing here writes to Jira or GitHub.

use prw_core::door::Moved;
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use serde_json::Value;

use crate::event::StepEvent;
use crate::prs::{self, Pr};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::{claims, order, read};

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
}

impl Facts<'_> {
    /// The move the picture asks of the step table in `step`: (event, why), or none.
    pub fn event(&self, step: Step) -> Option<(StepEvent, &str)> {
        let ended = !self.prs.is_empty() && self.prs.iter().all(|pr| !pr.open());
        if self.done && step != Step::Done && !Step::AFTER_PR.contains(&step) {
            return Some((StepEvent::AllMerged, "Jira says Done"));
        }
        if Step::AFTER_PR.contains(&step) && ended {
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

/// One pass over the rows: each ticket with a kept step is sent its picture. `siblings` picks the moves of the
/// waiting subtasks, which read the steps the first pass left.
fn pass(
    conn: &mut Connection,
    reg: &Registry,
    state_dir: &StateDir,
    rows: &[&Value],
    siblings: bool,
    now: i64,
) -> Vec<String> {
    let steps = Ticket::with_steps(conn, rows);
    let needs = order::needs(conn, rows);
    let prs = prs::by_ticket(conn);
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
            blocker: order::blocker(rows, (&steps, &needs), key),
            claimed: claims::held(conn, key).is_some(),
            on_it: None,
        };
        let Some(step) = ticket.step() else {
            continue;
        };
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
                    "finishing" => {
                        lines.extend(crate::ticket::tell_to_finish(conn, state_dir, key))
                    }
                    "plan" => lines.push(
                        ticket
                            .begin_plan(state_dir, conn, row)
                            .unwrap_or_else(|why| format!("{key}: its plan did not start: {why}")),
                    ),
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
pub fn follow(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    data: &Value,
    now: i64,
) -> Vec<String> {
    let rows = read::all(data);
    let mut lines = crate::owndone::OwnDone {
        state_dir,
        reg,
        rows: &rows,
        now,
    }
    .run(conn);
    lines.extend(pass(conn, reg, state_dir, &rows, false, now));
    lines.extend(pass(conn, reg, state_dir, &rows, true, now));
    lines.extend(crate::stay::run(conn, state_dir, &rows, now));
    lines.extend(crate::autofix::switches(conn, state_dir));
    lines.extend(crate::cleanup::run(conn, state_dir, &rows));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr(merged: bool, closed: bool) -> Pr {
        Pr {
            repo: "orders".into(),
            number: "1".into(),
            merged,
            closed,
        }
    }

    fn facts<'a>(prs: &'a [Pr], done: bool) -> Facts<'a> {
        Facts {
            mine: true,
            done,
            prs,
            blocker: None,
            claimed: false,
            on_it: None,
        }
    }

    #[test]
    fn the_prs_decide_the_step_after_pr() {
        let (open, merged, closed) = (pr(false, false), pr(true, true), pr(false, true));
        assert_eq!(
            facts(std::slice::from_ref(&merged), false)
                .event(Step::Pr)
                .unwrap()
                .0,
            StepEvent::Merged
        );
        assert_eq!(
            facts(std::slice::from_ref(&closed), false)
                .event(Step::Pr)
                .unwrap()
                .0,
            StepEvent::PrClosed
        );
        assert_eq!(
            facts(&[merged.clone(), open.clone()], false).event(Step::Pr),
            None
        );
        assert_eq!(
            facts(&[closed], true).event(Step::Pr).unwrap().0,
            StepEvent::AllMerged
        );
        assert_eq!(
            facts(&[open], true).event(Step::Pr),
            None,
            "an open PR is not over"
        );
        assert_eq!(
            facts(&[merged], false).event(Step::Finishing),
            None,
            "the session finishes it"
        );
        assert_eq!(facts(&[], true).event(Step::Pr), None, "no PR to read");
        assert_eq!(
            facts(&[], true).event(Step::Plan).unwrap().0,
            StepEvent::AllMerged
        );
        assert_eq!(facts(&[], true).event(Step::Done), None, "done stays");
    }

    #[test]
    fn a_waiting_subtask_goes_on_when_nothing_blocks_it() {
        let mut waiting = facts(&[], false);
        assert_eq!(
            waiting.event(Step::Waits).unwrap().0,
            StepEvent::SiblingDone
        );
        waiting.blocker = Some("ABC-2");
        assert_eq!(waiting.event(Step::Waits), None);
    }

    #[test]
    fn a_waiting_subtask_with_someone_on_it_is_not_yours() {
        let mut waiting = facts(&[], false);
        waiting.on_it = Some("ABC-1: on it by hand: orders #138".into());
        assert_eq!(
            waiting.event(Step::Waits),
            Some((StepEvent::OnIt, "ABC-1: on it by hand: orders #138"))
        );
        assert_eq!(waiting.event(Step::NotYours), None, "and stays there");
    }

    #[test]
    fn a_claim_holds_a_ticket_and_its_waiting_subtasks_where_they_are() {
        let mut claimed = facts(&[], false);
        claimed.claimed = true;
        assert_eq!(claimed.event(Step::NotYours), None);
        assert_eq!(claimed.event(Step::Waits), None);
    }

    #[test]
    fn a_ticket_that_is_not_yours_is_left_and_taken_back() {
        let mut theirs = facts(&[], false);
        theirs.mine = false;
        assert_eq!(theirs.event(Step::Build).unwrap().0, StepEvent::Reassigned);
        assert_eq!(theirs.event(Step::Done), None);
        assert_eq!(
            facts(&[], false).event(Step::NotYours).unwrap().0,
            StepEvent::BackOnIt
        );
    }
}
