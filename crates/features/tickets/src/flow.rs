use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;
use std::collections::HashSet;

use crate::claims::Claims;
use crate::flowact::FlowAct;
use crate::localwork::{LocalSessions, LocalWork};
use crate::notmine::NotMine;
use crate::order::Needs;
use crate::parts::Parts;
use crate::prs::Pr;
use crate::read;
use crate::reopen::Reopen;
use crate::rules::flow::{At, Facts, TicketFlags, WorkFlags};
use crate::shell::Shell;
use crate::step::{Step, DELIVERED_FACTS};
use crate::steps::Steps;
use crate::teammate::TeammateWait;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

pub const TABLE: &str = "step";

pub struct Flow<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
    pub reads: Option<&'a dyn GitHost>,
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

    fn pass(&self, conn: &mut Db, rows: &[&Value], siblings: bool) -> Vec<String> {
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
        let Some(table) = reg.table(TABLE) else {
            return Vec::new();
        };
        let shell = Shell { reg, now };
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
            let teammate = TeammateWait::in_rows(rows, key);
            let blocker = needs
                .blocker(rows, &steps, key)
                .or_else(|| teammate.as_ref().map(|wait| wait.key.as_str()));
            let mut facts = Facts {
                mine: row["mine"] == true,
                done: read::done(row),
                prs: prs.get(key).map_or(&[], Vec::as_slice),
                blocker,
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
            let at = At {
                key,
                step,
                version: ticket.version(),
            };
            let decision = facts.decide(&at, table, siblings);
            if decision.changes.is_empty() {
                continue;
            }
            let act = FlowAct {
                run: &run,
                key,
                row,
            };
            match shell.run(conn, &decision, &act) {
                Ok(said) => lines.extend(said),
                Err(why) => lines.push(format!("{key}: {why}")),
            }
        }
        lines
    }

    pub fn follow(&self, conn: &mut Db, data: &Value) -> Vec<String> {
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
