use prw_core::table::{Registry, Who};
use prw_store::store::Connection;
use prw_types::statedir::StateDir;

use crate::claims::Claims;
use crate::event::StepEvent;
use crate::localwork::LocalWork;
use crate::prs::{self, Pr};
use crate::read::{self, Read};
use crate::step::Step;
use crate::steps::Steps;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::work::Work;
use crate::Error;

pub struct Reopen<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
}

impl Reopen<'_> {
    pub fn next_fix(branch: &str) -> String {
        let counted = branch.rsplit_once('-').and_then(|(head, count)| {
            let count: u32 = count.parse().ok()?;
            head.ends_with("-fix")
                .then(|| format!("{head}-{}", count + 1))
        });
        counted.unwrap_or_else(|| {
            if branch.ends_with("-fix") {
                format!("{branch}-2")
            } else {
                format!("{branch}-fix")
            }
        })
    }

    pub fn waits(&self, conn: &Connection) -> bool {
        let key = self.key;
        let ticket = Ticket::of(conn, key);
        ticket.step() == Some(Step::Plan)
            && Self::fixing(conn, key)
            && Pr::by_ticket(conn)
                .get(key)
                .is_none_or(|list| prs::open(list).is_none())
            && ticket.sessions(conn).is_empty()
    }

    pub fn fixing(conn: &Connection, key: &str) -> bool {
        Work::of(conn, key).is_some_and(|work| !work.branch.is_empty())
    }

    pub fn restart(&self, conn: &mut Connection) -> Result<(), Error> {
        let key = self.key;
        LocalWork::clear(self.state_dir, conn, key);
        Steps::undone(conn, key)?;
        let mut work = Work::of(conn, key).unwrap_or(Work {
            repo: String::new(),
            folder: String::new(),
            branch: String::new(),
        });
        let base = Pr::merged_branch(conn, key).unwrap_or_else(|| work.branch_or(key).into());
        work.branch = Self::next_fix(&base);
        work.keep(conn, key)?;
        Ok(())
    }

    pub fn back(
        &self,
        conn: &mut Connection,
        reg: &Registry,
        who: Who,
        why: &str,
        now: i64,
    ) -> Result<(), Error> {
        let key = self.key;
        let ticket = Ticket::of(conn, key);
        if !Self::delivered(conn, &ticket) {
            return Err(Error::Refused(Self::not_done(&ticket, key)));
        }
        ticket.advance((conn, reg), (StepEvent::Reopened, why), who, now)?;
        self.restart(conn)
    }

    fn free(&self, conn: &Connection) -> Result<(), Error> {
        let key = self.key;
        let on_it = Claims::held(conn, key).or_else(|| Ticket::of(conn, key).on_it_now(conn));
        on_it.map_or(Ok(()), |line| Err(Error::Refused(line)))
    }

    pub fn start(&self, conn: &mut Connection, run: &TicketRun<'_>) -> Result<String, Error> {
        let (state_dir, key) = (self.state_dir, self.key);
        self.free(conn)?;
        let ticket = Ticket::of(conn, key);
        if !ticket.sessions(conn).is_empty() {
            return Ok(format!("{key}: a session works on it"));
        }
        let data = Read::kept(conn);
        let row = read::all(&data)
            .into_iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let kept = Work::of(conn, key);
        let branch = kept.as_ref().map(|work| work.branch.clone());
        let mut work = match kept.filter(|work| !work.repo.is_empty()) {
            Some(work) => work,
            None => Work {
                branch: branch.unwrap_or_default(),
                ..Work::prepare(state_dir, conn, run.git, run.branches, run.reads, row)?
            },
        };
        if work.branch.is_empty() {
            work.branch = Self::next_fix(key);
        }
        if work.folder.is_empty() {
            work.folder = Work::checkout(state_dir, run.git, run.branches, &work.repo, key)?
                .unwrap_or_default();
        }
        work.keep(conn, key)?;
        let launcher = run.launcher();
        let said = work.launch_plan(&launcher, state_dir, conn, row, true)?;
        Ok(said)
    }

    pub fn asked(
        &self,
        conn: &mut Connection,
        reg: &Registry,
        run: &TicketRun<'_>,
        now: i64,
    ) -> Result<String, Error> {
        if !self.waits(conn) {
            self.free(conn)?;
            self.back(conn, reg, Who::You, "you asked for its fix", now)?;
        }
        self.start(conn, run)
    }

    pub(crate) fn delivered(conn: &Connection, ticket: &Ticket) -> bool {
        match ticket.step() {
            Some(step) => step == Step::Done,
            None => Pr::delivered(conn, ticket.key()),
        }
    }

    fn not_done(ticket: &Ticket, key: &str) -> String {
        let step = ticket.step_word().unwrap_or_else(|| "no step".into());
        format!("{key} is in {step}: ticket-start starts a ticket that is done or has a merged PR")
    }
}

#[cfg(test)]
#[path = "tests/reopen.rs"]
mod tests;
