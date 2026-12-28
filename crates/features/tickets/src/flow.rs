use prw_sessions::record::Record;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;
use std::collections::HashSet;

use crate::children::Children;
use crate::flowact::FlowAct;
use crate::gone::Gone;
use crate::listing::Listing;
use crate::localwork::LocalWork;
use crate::mover::REOPENED;
use crate::notmine::NotMine;
use crate::order::Needs;
use crate::owedplan::OwedPlans;
use crate::parts::Parts;
use crate::path;
use crate::prs::{Pr, TicketPrs};
use crate::question::Question;
use crate::read;
use crate::reopen::Reopen;
use crate::rules::flow::{At, Facts, PlanFlags, TicketFlags, WorkFlags};
use crate::shell::Shell;
use crate::step::{Step, DELIVERED_FACTS};
use crate::steps::Steps;
use crate::teammate::TeammateWait;
use crate::tellowed::TellOwed;
use crate::ticket::Ticket;
use crate::ticketclaims::TicketClaims;
use crate::ticketrun::TicketRun;
use crate::unread::Unread;

pub const TABLE: &str = "step";

pub struct Flow<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Registry,
    pub now: i64,
}

impl Flow<'_> {
    fn reopened(row: &Value, no_code: bool) -> Option<String> {
        let category = row["category"].as_str().filter(|word| !word.is_empty())?;
        let status = row["status"].as_str().unwrap_or("");
        let open_again = if no_code {
            path::plain(status) == path::plain(REOPENED)
        } else {
            !DELIVERED_FACTS.contains(&category)
        };
        open_again.then(|| {
            let said = if status.is_empty() {
                "it is open again"
            } else {
                status
            };
            format!("Jira says {said}: back to Plan")
        })
    }

    fn flags(
        &self,
        conn: &Db,
        ticket: &Ticket,
        strayed: bool,
        round: &[Pr],
    ) -> Result<TicketFlags, Unread> {
        let key = ticket.key();
        Ok(TicketFlags {
            strayed,
            parts: Parts::has(conn, key)?,
            part_left: ticket.step() == Some(Step::Pr)
                && Parts { run: self.run }.left(conn, key, round)?,
        })
    }

    fn apply_reopen(
        state_dir: &StateDir,
        conn: &Db,
        prs: &TicketPrs,
        key: &str,
        facts: &mut Facts<'_>,
    ) {
        let waits = Reopen { state_dir, key }.waits(conn, prs);
        facts.work.fixing = Reopen::fixing(conn, key) && !waits;
        facts.plan.no_code &= !waits;
    }

    fn plan_flags(conn: &Db, live: &[Record], key: &str, planned: &Steps) -> PlanFlags {
        PlanFlags {
            no_code: planned.yours_only(),
            session_live: !Ticket::sessions_in(live, key).is_empty(),
            local_ran: LocalWork::ran(conn, key),
        }
    }

    #[cfg(test)]
    fn pass(&self, conn: &mut Db, rows: &[&Value], siblings: bool) -> Vec<String> {
        let live = Record::live(conn).unwrap_or_default();
        self.pass_on(
            conn,
            &prw_pr::pictureshelf::PictureShelf::new(),
            &live,
            rows,
            siblings,
            &Listing::NotRead,
        )
        .unwrap()
    }

    fn passes(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        live: &[Record],
        rows: &[&Value],
        gone: &[Value],
        listing: &Listing,
    ) -> Vec<String> {
        let with_gone: Vec<&Value> = rows.iter().copied().chain(gone).collect();
        let mut lines = Vec::new();
        for (siblings, rows) in [(false, with_gone.as_slice()), (true, rows)] {
            match self.pass_on(conn, shelf, live, rows, siblings, listing) {
                Ok(said) => lines.extend(said),
                Err(unread) => {
                    lines.push(unread.line("no ticket moves"));
                    break;
                }
            }
        }
        lines
    }

    fn check_found(
        conn: &Db,
        ticket: &Ticket,
        step: Step,
        facts: &mut Facts<'_>,
        prs: &TicketPrs,
        listing: &Listing,
    ) -> Option<String> {
        let free = step == Step::NotYours || (step == Step::Waits && facts.blocker.is_none());
        if free && facts.mine && !facts.claimed && !facts.done {
            match ticket.found_in(conn, prs, listing) {
                Ok(found) => facts.on_it = found,
                Err(why) => return Some(format!("{}: stays where it is: {why}", ticket.key())),
            }
        }
        None
    }

    fn pass_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        live: &[Record],
        rows: &[&Value],
        siblings: bool,
        listing: &Listing,
    ) -> Result<Vec<String>, Unread> {
        let Self { run, reg, now } = *self;
        let state_dir = run.state_dir;
        let Some(table) = reg.table(TABLE) else {
            return Ok(Vec::new());
        };
        let shell = Shell { reg, now };
        let steps = Ticket::with_steps(conn, rows);
        let strayed = if siblings {
            HashSet::new()
        } else {
            NotMine::read(conn, rows, &steps)
        };
        let needs = Needs::of(conn, rows);
        let children = Children::of(rows);
        let claims = TicketClaims::read(conn).map_err(Unread::Claims)?;
        let prs = TicketPrs::read_checked_on(conn, shelf).map_err(Unread::PullRequests)?;
        let teammates = TeammateWait::by_story(rows);
        let finishes = Ticket::finishes(state_dir);
        let mut lines = Vec::new();
        for row in rows {
            let key = row["key"].as_str().unwrap_or("");
            let Some(ticket) = steps.get(key) else {
                continue;
            };
            let teammate = teammates.get(key);
            let blocker = needs
                .blocker(&children, &steps, key)
                .or_else(|| teammate.map(|wait| wait.key.as_str()));
            let round_prs = prs.of_round(conn, key);
            let planned = Steps::of(state_dir, conn, key);
            let no_code_done = (planned.yours_only() || LocalWork::of(state_dir, key).is_some())
                && round_prs.is_empty()
                && !prs.delivered(key);
            let Ok(flags) = self
                .flags(conn, ticket, strayed.contains(key), &round_prs)
                .map_err(|unread| lines.push(unread.line(&format!("{key} stays where it is"))))
            else {
                continue;
            };
            let mut facts = Facts {
                mine: row["mine"] == true,
                done: read::done(row),
                prs: &round_prs,
                unread_pr: prs.unread(),
                blocker,
                claimed: claims.held(key),
                on_it: None,
                reopened: Self::reopened(row, no_code_done),
                asked_version: Question::asked_version(conn, key),
                work: WorkFlags {
                    fixing: false,
                    finishes,
                    hand: planned.hand().is_some(),
                },
                flags,
                plan: Self::plan_flags(conn, live, key, &planned),
            };
            let Some(step) = ticket.step() else {
                continue;
            };
            if step != Step::Done {
                Self::apply_reopen(state_dir, conn, &prs, key, &mut facts);
            }
            if let Some(line) = Self::check_found(conn, ticket, step, &mut facts, &prs, listing) {
                lines.push(line);
                continue;
            }
            let at = At {
                key,
                step,
                version: ticket.version(),
            };
            lines.extend(facts.unread_line(&at).filter(|_| !siblings));
            let decision = facts.decide(&at, table, siblings);
            if decision.changes.is_empty() {
                continue;
            }
            let act = FlowAct {
                run,
                reg,
                key,
                row,
                now,
            };
            match shell.run(conn, &decision, &act) {
                Ok(said) => lines.extend(said),
                Err(why) => lines.push(format!("{key}: {why}")),
            }
        }
        Ok(lines)
    }

    #[cfg(test)]
    pub fn follow(&self, conn: &mut Db, data: &Value) -> Vec<String> {
        let live = Record::live(conn).unwrap_or_default();
        self.follow_on(
            conn,
            data,
            &prw_pr::pictureshelf::PictureShelf::new(),
            &live,
            &Listing::NotRead,
        )
    }

    pub fn follow_on(
        &self,
        conn: &mut Db,
        data: &Value,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        live: &[Record],
        listing: &Listing,
    ) -> Vec<String> {
        let Self { run, reg, now } = *self;
        let TicketRun {
            state_dir,
            sessions,
            programs,
            git,
            branches,
            ..
        } = *run;
        let rows = read::all(data);
        let mut lines = crate::owndone::OwnDone {
            run,
            reg,
            rows: &rows,
            now,
        }
        .run_on(conn, shelf);
        lines.extend(TellOwed { run }.all(conn, &rows));
        lines.extend(OwedPlans { run, reg, now }.all(conn, &rows));
        let gone = Gone {
            run,
            reg,
            data,
            rows: &rows,
        }
        .rows(conn)
        .unwrap_or_else(|unread| {
            lines.push(unread.line("no ticket that left My tickets moves"));
            Vec::new()
        });
        lines.extend(self.passes(conn, shelf, live, &rows, &gone, listing));
        lines.extend(LocalWork::start_all_on(state_dir, conn, shelf, &rows, run));
        lines.extend(
            crate::stay::Stay {
                state_dir,
                sessions,
                programs,
                now,
            }
            .run_on(conn, shelf, &rows),
        );
        lines.extend(crate::autofix::AutoFix { state_dir }.switches_on(conn, shelf));
        lines.extend(
            crate::cleanup::Cleanup {
                state_dir,
                git,
                branches,
                now,
            }
            .run_on(conn, shelf),
        );
        lines
    }
}

#[cfg(test)]
#[path = "tests/localdone.rs"]
mod localdone;
#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
