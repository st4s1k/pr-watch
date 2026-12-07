use prw_core::branches::Branches;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prreads::PrReads;
use prw_core::sessions::Sessions;
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::TicketBoard;
use prw_store::door::Moved;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use serde_json::Value;
use std::collections::HashSet;

use crate::claims::Claims;
use crate::event::StepEvent;
use crate::localwork::{LocalSessions, LocalWork};
use crate::notmine::NotMine;
use crate::order::Needs;
use crate::parts::Parts;
use crate::prs::{self, Pr};
use crate::read;
use crate::reopen::Reopen;
use crate::step::{Step, DELIVERED_FACTS};
use crate::steps::Steps;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

pub const TABLE: &str = "step";
const BY: Who = Who::Check;

pub struct WorkFlags {
    pub fixing: bool,
    pub finishes: bool,
    pub hand: bool,
}

pub struct TicketFlags {
    pub strayed: bool,
    pub parts: bool,
}

pub struct Facts<'a> {
    pub mine: bool,
    pub done: bool,
    pub prs: &'a [Pr],
    pub blocker: Option<&'a str>,
    pub claimed: bool,
    pub on_it: Option<String>,
    pub reopened: Option<String>,
    pub work: WorkFlags,
    pub flags: TicketFlags,
}

impl Facts<'_> {
    pub fn event(&self, step: Step) -> Option<(StepEvent, String)> {
        if step == Step::Done {
            return self
                .reopened
                .as_deref()
                .filter(|_| self.mine)
                .map(|why| (StepEvent::Reopened, why.to_string()));
        }
        let ended = !self.prs.is_empty() && self.prs.iter().all(|pr| !pr.open());
        if self.done && !self.work.fixing && step != Step::Done && !Step::AFTER_PR.contains(&step) {
            return Some((StepEvent::AllMerged, "Jira says Done".into()));
        }
        if Step::AFTER_PR.contains(&step)
            && !matches!(step, Step::MovingJira | Step::YourCall)
            && ended
        {
            if self.done {
                return Some((
                    StepEvent::AllMerged,
                    "Jira says Done and no PR is open".into(),
                ));
            }
            let merged = self.prs.iter().any(|pr| pr.merged);
            match (step, merged) {
                (Step::Pr, true) => return Some((StepEvent::Merged, "its last PR merged".into())),
                (Step::Pr, false) => {
                    return Some((StepEvent::PrClosed, "its last PR closed".into()))
                }
                _ => {}
            }
        }
        if step == Step::Finishing && !self.work.finishes {
            return Some(if self.work.hand {
                (StepEvent::ByHand, "a part by hand is left".into())
            } else {
                (
                    StepEvent::Delivered,
                    "Finish in Jira is off: nothing is owed".into(),
                )
            });
        }
        if self.mine && !self.claimed && !self.flags.parts && Step::HAND_PR.contains(&step) {
            if let Some(pr) = prs::open(self.prs) {
                return Some((
                    StepEvent::PrOpened,
                    format!("a PR of yours is open: #{}", pr.number),
                ));
            }
        }
        if !self.mine && self.flags.strayed && Step::WORKING.contains(&step) {
            return Some((
                StepEvent::Reassigned,
                "it is not yours in Jira any more".into(),
            ));
        }
        if step == Step::NotYours && self.mine && !self.claimed && self.on_it.is_none() {
            return Some((StepEvent::BackOnIt, "it is yours in Jira again".into()));
        }
        if step == Step::Waits && self.blocker.is_none() && !self.claimed {
            return Some(match &self.on_it {
                Some(line) => (StepEvent::OnIt, line.clone()),
                None => (StepEvent::SiblingDone, "its sibling is done or over".into()),
            });
        }
        None
    }
}

pub struct Flow<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn Branches>,
    pub reads: Option<&'a dyn PrReads>,
    pub reg: &'a Registry,
    pub now: i64,
}

impl Flow<'_> {
    fn reopened(row: &Value) -> Option<String> {
        let category = row["category"].as_str().filter(|word| !word.is_empty())?;
        (!DELIVERED_FACTS.contains(&category)).then(|| {
            format!(
                "Jira says {}: back to Plan",
                row["status"].as_str().unwrap_or("it is open again")
            )
        })
    }

    fn pass(&self, conn: &mut Connection, rows: &[&Value], siblings: bool) -> Vec<String> {
        let Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira,
            git,
            branches,
            reads,
            reg,
            now,
        } = *self;
        let run = TicketRun {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira,
            git,
            branches,
            reads,
        };
        let steps = Ticket::with_steps(conn, rows);
        let strayed = if siblings {
            HashSet::new()
        } else {
            NotMine::read(conn, rows, &steps)
        };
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
                work: WorkFlags {
                    fixing: false,
                    finishes,
                    hand: Steps::of(state_dir, conn, key).hand().is_some(),
                },
                flags: TicketFlags {
                    strayed: strayed.contains(key),
                    parts: Parts::has(conn, key),
                },
            };
            let Some(step) = ticket.step() else {
                continue;
            };
            if step != Step::Done {
                let fixing = Reopen::fixing(conn, key);
                facts.work.fixing = fixing && !Reopen { state_dir, key }.waits(conn);
            }
            let free = step == Step::NotYours || (step == Step::Waits && facts.blocker.is_none());
            if free && facts.mine && !facts.claimed && !facts.done {
                match ticket.found(state_dir, conn, branches, true) {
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
            match ticket.advance((conn, reg), (event, &why), BY, now) {
                Ok(Moved::Moved { from, to, .. }) => {
                    let line = format!("{key}: {from} → {to}: {why}");
                    log::action(&line);
                    lines.push(line);
                    match to.as_str() {
                        "finishing" => lines.extend(run.tell_to_finish(conn, key)),
                        "plan" if event == StepEvent::Reopened => lines.extend(
                            Reopen { state_dir, key }
                                .restart(conn)
                                .err()
                                .map(|why| format!("{key}: its fix branch was not kept: {why}")),
                        ),
                        "plan" => {
                            lines.push(run.begin_plan(conn, key, row).unwrap_or_else(|why| {
                                format!("{key}: its plan did not start: {why}")
                            }));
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

    pub fn follow(&self, conn: &mut Connection, data: &Value) -> Vec<String> {
        let Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira,
            git,
            branches,
            reads,
            reg,
            now,
        } = *self;
        let rows = read::all(data);
        let mut lines = crate::owndone::OwnDone {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira,
            git,
            branches,
            reads,
            reg,
            rows: &rows,
            now,
        }
        .run(conn);
        lines.extend(self.pass(conn, &rows, false));
        lines.extend(self.pass(conn, &rows, true));
        lines.extend(LocalWork::start_all(
            state_dir,
            conn,
            &rows,
            &LocalSessions {
                sessions,
                programs,
                claude,
                notifier,
                jira,
            },
        ));
        lines.extend(
            crate::stay::Stay {
                state_dir,
                sessions,
                programs,
                jira,
                now,
            }
            .run(conn, &rows),
        );
        lines.extend(crate::autofix::AutoFix { state_dir }.switches(conn));
        lines.extend(
            crate::cleanup::Cleanup {
                state_dir,
                git,
                branches,
            }
            .run(conn, &rows),
        );
        lines
    }
}

#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
