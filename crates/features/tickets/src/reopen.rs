use prw_core::table::Who;
use prw_sessions::lane::{Direct, Lane};
use prw_store::door;
use prw_store::registry::Registry;
use prw_store::store::{AsRx, Db};
use prw_types::statedir::StateDir;

use crate::claims::Claims;
use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::localwork::LocalWork;
use crate::parts::Parts;
use crate::prs::{self, Pr, TicketPrs};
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

    pub fn waits(&self, conn: &Db, prs: &TicketPrs) -> bool {
        let key = self.key;
        let ticket = Ticket::of(conn, key);
        ticket.step() == Some(Step::Plan)
            && Self::fixing(conn, key)
            && prs::open(prs.of(key)).is_none()
            && ticket.has_no_session(conn)
    }

    pub fn fixing(conn: &impl AsRx, key: &str) -> bool {
        Work::of(conn, key).is_some_and(|work| !work.branch.is_empty())
    }

    pub fn since(conn: &impl AsRx, key: &str) -> Option<i64> {
        let row = door::MoveRow::newest(conn, TABLE, key, StepEvent::Reopened.as_str())
            .ok()
            .flatten()?;
        prw_types::clock::parse(&row.at)
    }

    pub fn restart(&self, conn: &mut Db) -> Result<(), Error> {
        let key = self.key;
        LocalWork::clear(self.state_dir, conn, key);
        Parts::clear(conn, key)?;
        let mut work = Work::of(conn, key).unwrap_or(Work {
            repo: String::new(),
            folder: String::new(),
            branch: String::new(),
        });
        let base = Pr::merged_branch(conn, key).unwrap_or_else(|| work.branch_or(key).into());
        work.branch = Self::next_fix(&base);
        work.keep(conn, key)
            .map_err(|why| Error::Stored(format!("its fix branch was not kept: {why}")))?;
        Steps::undone(conn, key).map_err(|why| {
            Error::Stored(format!("the Done on its old steps was not cleared: {why}"))
        })
    }

    pub fn back(
        &self,
        conn: &mut Db,
        reg: &Registry,
        who: Who,
        why: &str,
        now: i64,
    ) -> Result<(), Error> {
        let key = self.key;
        let ticket = Ticket::of(conn, key);
        if !Self::delivered(&TicketPrs::read(conn), &ticket) {
            return Err(Error::Refused(Self::not_done(&ticket, key)));
        }
        ticket.advance(conn, reg, StepEvent::Reopened, why, who, now)?;
        self.restart(conn)
    }

    fn free(&self, conn: &Db) -> Result<(), Error> {
        let key = self.key;
        let on_it = Claims::held(conn, key)
            .or_else(|| Ticket::of(conn, key).on_it_now(&TicketPrs::read(conn)));
        on_it.map_or(Ok(()), |line| Err(Error::Refused(line)))
    }

    pub fn start(&self, conn: &mut Db, run: &TicketRun<'_>) -> Result<String, Error> {
        self.start_in(&Direct::on(conn), run)
    }

    pub fn start_in(&self, lane: &impl Lane, run: &TicketRun<'_>) -> Result<String, Error> {
        let (state_dir, key) = (self.state_dir, self.key);
        let planned = lane.read(|conn| {
            self.free(conn)?;
            if !Ticket::of(conn, key).sessions(conn)?.is_empty() {
                return Ok::<_, Error>(Err(format!("{key}: a session works on it")));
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
            work.ensure_folder(state_dir, conn, run.git, run.branches, key)?;
            Ok(Ok((work, row.clone())))
        })??;
        let (work, row) = match planned {
            Ok(planned) => planned,
            Err(line) => return Ok(line),
        };
        let (own, kept) = (key.to_string(), work.clone());
        lane.write(move |conn| kept.keep(conn, &own))??;
        let launcher = run.launcher();
        Ok(lane.read(|conn| work.launch_plan(&launcher, state_dir, conn, &row, true))??)
    }

    pub fn asked(
        &self,
        conn: &mut Db,
        reg: &Registry,
        run: &TicketRun<'_>,
        now: i64,
    ) -> Result<String, Error> {
        if !self.waits(conn, &TicketPrs::read(conn)) {
            self.free(conn)?;
            self.back(conn, reg, Who::You, "you asked for its fix", now)?;
        }
        self.start(conn, run)
    }

    pub(crate) fn delivered(prs: &TicketPrs, ticket: &Ticket) -> bool {
        match ticket.step() {
            Some(step) => step == Step::Done,
            None => prs.delivered(ticket.key()),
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
