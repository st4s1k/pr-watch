//! A ticket Jira reopened after its PR merged. It goes back to Plan (the check, or `prw ticket-start`) and waits for
//! Start or its Ticket chat: no session starts by itself. Its fix PR goes on a branch of its own, `<branch>-fix`, then
//! `-fix-2` (`next_fix`), and the Jira move records of its merge are forgotten when that PR opens (`Moves::reopened`),
//! so the merge closes the ticket again.
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};

use crate::claims::Claims;
use crate::event::StepEvent;
use crate::moves::Moves;
use crate::prs::{self, Pr};
use crate::read::{self, Read};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::work::Work;
use crate::Error;

/// The reopened ticket `key`.
pub struct Reopen<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
}

impl Reopen<'_> {
    /// The branch after `branch`: `X-fix` for `X`, `X-fix-2` for `X-fix`, then up by one.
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

    /// True when the ticket waits for Start: its step is Plan, a reopen kept its fix branch, no PR is open and no
    /// session works on it. The branch marks the reopen, so a ticket that went Done without a PR of yours waits too.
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

    /// True when a reopen kept a fix branch for the ticket.
    pub fn fixing(conn: &Connection, key: &str) -> bool {
        Work::of(conn, key).is_some_and(|work| !work.branch.is_empty())
    }

    /// Keeps the fix branch the next PR goes on: the last merged PR's branch with `-fix`, else after the one kept (the
    /// ticket's key at first).
    pub fn keep_branch(&self, conn: &mut Connection) -> Result<(), Error> {
        let key = self.key;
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

    /// Moves a done ticket, or one with a merged PR and no step, back to Plan by `who`, and keeps its fix branch.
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
        self.keep_branch(conn)
    }

    /// Refused when you claimed the ticket, or an open PR of yours or a teammate's is on it.
    fn free(&self, conn: &Connection) -> Result<(), Error> {
        let key = self.key;
        let on_it = Claims::held(conn, key).or_else(|| Ticket::of(conn, key).on_it_now(conn));
        on_it.map_or(Ok(()), |line| Err(Error::Refused(line)))
    }

    /// Starts the plan session of the reopened ticket, in its folder, on its fix branch.
    pub fn start(&self, conn: &mut Connection) -> Result<String, Error> {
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
                ..Work::prepare(state_dir, conn, row)?
            },
        };
        if work.branch.is_empty() {
            work.branch = Self::next_fix(key);
        }
        if work.folder.is_empty() {
            work.folder = Work::checkout(state_dir, &work.repo, key)?.unwrap_or_default();
        }
        work.keep(conn, key)?;
        let said = work.launch_plan(state_dir, row, true)?;
        Moves::restarted(conn, key);
        Ok(said)
    }

    /// `prw ticket-start`, on your ask: a done ticket (or one with a merged PR and no step) goes back to Plan, then its
    /// session starts; one that waits at Plan only starts.
    pub fn asked(&self, conn: &mut Connection, reg: &Registry, now: i64) -> Result<String, Error> {
        if !self.waits(conn) {
            self.free(conn)?;
            self.back(conn, reg, Who::You, "you asked for its fix", now)?;
        }
        self.start(conn)
    }

    /// True for a done ticket, or one with a merged PR and no step.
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
