use crate::claimer::Claimer;
use crate::read::Read;
use crate::Error;
use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::listed::Listed;
use prw_sessions::messenger::Messenger;
use prw_sessions::record::Record;
use prw_store::door::Moved;
use prw_store::registry::Registry;
use prw_store::store::{AsRx, Db};
use prw_store::{claimed, keep};
use prw_types::claim::{Claim, Holder};
use prw_types::statedir::StateDir;
use prw_types::{clock, TicketKey};
use serde_json::Value;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::event::StepEvent;
use crate::prs::{self, Pr, TicketPrs};
use crate::read;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const BY: Who = Who::You;

pub struct Claims<'a> {
    pub run: &'a TicketRun<'a>,
}

impl Claims<'_> {
    pub fn held(conn: &impl AsRx, key: &str) -> Option<String> {
        #[cfg(test)]
        crate::looks::Looks::claim_read();
        let ticket: TicketKey = key.parse().ok()?;
        claimed::Claims::held_in(conn, &ticket)
    }

    pub(crate) fn reach(conn: &Db, key: &str) -> Vec<String> {
        let data = Read::kept(conn);
        let mut keys = vec![key.to_string()];
        keys.extend(
            read::all(&data)
                .into_iter()
                .filter(|row| row["parent"]["key"] == key && row["mine"] == true)
                .filter_map(|row| row["key"].as_str().map(String::from)),
        );
        keys
    }

    pub fn claim(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        holder: Holder,
        now: i64,
    ) -> Result<String, Error> {
        self.claim_in(&Direct::on(conn), &Arc::new(reg.clone()), key, holder, now)
    }

    pub fn own(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        by: &str,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        self.own_in(&Direct::on(conn), &Arc::new(reg.clone()), key, by, why, now)
    }

    pub(crate) fn own_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        by: &str,
        why: &str,
        now: i64,
    ) -> Result<String, Error> {
        if key.parse::<TicketKey>().is_err() {
            return Err(Error::NoJiraKey(key.to_string()));
        }
        if why.trim().is_empty() {
            return Err(Error::Refused(
                "yield needs the reason: ticket-workflow yield <KEY> \"<why>\"".into(),
            ));
        }
        let story = lane.read(|conn| {
            let data = Read::kept(conn);
            read::all(&data)
                .iter()
                .any(|row| row["parent"]["key"] == key)
        })?;
        if story {
            return Err(Error::Refused(
                "yield takes a subtask or a lone ticket".into(),
            ));
        }
        let holder = Holder::Own {
            by: by.to_string(),
            why: why.to_string(),
        };
        let said = self.claim_in(lane, reg, key, holder, now)?;
        Ok(if said.contains("claimed already") {
            said
        } else {
            format!("{key}: your own task. PR Watch starts nothing on it; this session ends now.")
        })
    }

    pub fn own_task(conn: &Db, key: &str) -> Option<String> {
        let ticket: TicketKey = key.parse().ok()?;
        claimed::Claims(conn).kept(&ticket)?.own().map(String::from)
    }

    pub fn list(claims: &[(TicketKey, Claim)], records: &[Record], running: &[String]) -> String {
        if claims.is_empty() {
            return "Nothing is claimed. PR Watch may work on every ticket of yours.\n".into();
        }
        claims
            .iter()
            .map(|(key, claim)| Self::line(key.as_str(), claim, records, running))
            .collect()
    }

    fn line(key: &str, claim: &Claim, records: &[Record], running: &[String]) -> String {
        let named = Claimer {
            key,
            claim,
            records,
            running: &[],
        }
        .name();
        let at = claim.at.as_str();
        let since = clock::parse(at).map_or_else(|| at.to_string(), clock::long);
        let mut mine = records
            .iter()
            .filter(|one| one.id.as_str() == named)
            .peekable();
        let state = if mine.clone().any(|one| one.state != "ended")
            || running.iter().any(|one| one == named)
        {
            "live"
        } else if mine.peek().is_some() {
            "ended"
        } else {
            "no session"
        };
        let mut line = format!("{key}  {named}  since {since}  {state}");
        if let Some(why) = claim.own() {
            let _ = write!(line, "  yielded: {why}");
        }
        line.push('\n');
        line
    }

    pub fn claim_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        holder: Holder,
        now: i64,
    ) -> Result<String, Error> {
        let TicketRun {
            state_dir,
            sessions,
            programs,
            ..
        } = *self.run;
        let ticket: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        if let Some(before) = lane.read(|conn| claimed::Claims(conn).kept(&ticket))? {
            return Ok(format!(
                "{key}: claimed already, by {} since {}.",
                before.name(),
                before.at
            ));
        }
        let claim = Claim {
            holder,
            at: clock::stamp(now),
        };
        let (state, shared, own) = (state_dir.clone(), Arc::clone(reg), key.to_string());
        let closing =
            lane.write(move |conn| Self::keep_claim(conn, &shared, &state, &own, &claim, now))??;
        let end = prw_sessions::end::End::of(state_dir, sessions, programs);
        for session in &closing {
            end.close_in(lane, session).or_log("close ticket session");
        }
        Ok(format!(
        "{key}: claimed. PR Watch starts nothing on it; its own session on it stops before its next step."
    ))
    }

    fn keep_claim(
        conn: &mut Db,
        reg: &Registry,
        state_dir: &StateDir,
        key: &str,
        claim: &Claim,
        now: i64,
    ) -> Result<Vec<Record>, Error> {
        let ticket: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        if claimed::Claims(conn).kept(&ticket).is_some() {
            return Err(Error::Stale);
        }
        keep::Keep::on(conn).note_put(claimed::NOTE, key, &claim.note().to_string())?;
        let reached = Self::reach(conn, key);
        for one in &reached {
            autofix::FixOwner::clear_taken(conn, one)?;
        }
        let rows = Read::kept(conn);
        let rows = read::all(&rows);
        let steps = Ticket::with_steps(conn, &rows);
        let why = match claim.own() {
            Some(why) => format!("{key} is your own task: {why}"),
            None => claimed_why(key),
        };
        let mut closing = Vec::new();
        let at_work = reached
            .iter()
            .filter_map(|one| steps.get(one))
            .filter(|ticket| ticket.takes(reg, StepEvent::Claimed, BY));
        for ticket in at_work {
            if let Ok(Moved::Moved { .. }) =
                ticket.advance(conn, reg, StepEvent::Claimed, &why, BY, now)
            {
                closing.extend(ticket.sessions(conn));
            }
        }
        let all_prs = Pr::by_ticket(conn);
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_work: prw_store::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: false,
                rebase: false,
            },
        };
        for pr in reached.iter().filter_map(|one| all_prs.get(one)).flatten() {
            if pr.open() {
                autofix::FixOwner::clear_taken(ctx.conn, &pr.key())?;
                closing.extend(pr.leave_fixing(&mut ctx, &claimed_why(key)));
            }
        }
        Ok(closing)
    }

    pub fn unclaim(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        self.unclaim_in(&Direct::on(conn), &Arc::new(reg.clone()), key, now)
    }

    pub fn unclaim_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        self.give_back(lane, reg, key, now, true)
    }

    pub(crate) fn release_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        self.give_back(lane, reg, key, now, false)
    }

    fn give_back(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
        take: bool,
    ) -> Result<String, Error> {
        GiveBack {
            run: self.run,
            reg,
            by: BY,
            now,
            take,
        }
        .key_in(lane, key)
    }
}

fn claimed_why(key: &str) -> String {
    format!("you claimed {key}")
}

pub(crate) enum Yours<'a> {
    Open(&'a Pr),
    Ended,
    Nothing,
}

impl<'a> Yours<'a> {
    pub(crate) fn of(prs: &'a TicketPrs, key: &str) -> Self {
        match prs::open(prs.of(key)) {
            Some(pr) => Self::Open(pr),
            None if !prs.has_any(key) => Self::Nothing,
            None => Self::Ended,
        }
    }
}

pub(crate) struct GiveBack<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Arc<Registry>,
    pub by: Who<'static>,
    pub now: i64,
    pub take: bool,
}

impl GiveBack<'_> {
    pub(crate) fn key(&self, conn: &mut Db, key: &str) -> Result<String, Error> {
        self.key_in(&Direct::on(conn), key)
    }

    pub(crate) fn key_in(&self, lane: &impl Lane, key: &str) -> Result<String, Error> {
        let ticket: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        let Some((claim, told)) = lane.read(|conn| self.read(conn, key, &ticket))?? else {
            return Ok(format!("{key}: nobody claimed it."));
        };
        let handing = Handing {
            state_dir: self.run.state_dir.clone(),
            reg: Arc::clone(self.reg),
            key: key.to_string(),
            take: self.take && claim.own().is_none(),
            claim,
            by: self.by,
            now: self.now,
        };
        let Handed {
            open_prs,
            kept_prs,
            plans,
        } = lane.write(move |conn| handing.keep(conn))??;
        for (one, row) in &plans {
            self.run.begin_plan_in(lane, one, row).or_log("begin plan");
        }
        if let Some(session) = told {
            let text = Handing::take_message(key, &open_prs);
            if let Err(why) =
                Messenger::of(self.run.state_dir, self.run.claude).send(&session, &text)
            {
                log::action(&format!("{key}: {} was not told: {why}", session.name));
            }
        }
        if !kept_prs.is_empty() {
            return Ok(format!(
                "{key}: given back. PR Watch looks after {}.",
                kept_prs.join(", ")
            ));
        }
        Ok(format!("{key}: let go. PR Watch may start on it again."))
    }

    fn read(
        &self,
        conn: &Db,
        key: &str,
        ticket: &TicketKey,
    ) -> Result<Option<(Claim, Option<Listed>)>, Error> {
        let state_dir = self.run.state_dir;
        let Some(claim) = claimed::Claims(conn).kept(ticket) else {
            return Ok(None);
        };
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let steps = Ticket::with_steps(conn, &rows);
        let at_not_yours = |one: &str| {
            steps
                .get(one)
                .is_some_and(|ticket| ticket.id() == "not_yours")
        };
        let prs = TicketPrs::read(conn);
        if at_not_yours(key) && matches!(Yours::of(&prs, key), Yours::Ended) {
            return Err(Error::Refused(format!(
                "{key}: its PRs all merged or closed. It stays Not yours until Jira shows Done."
            )));
        }
        for one in Claims::reach(conn, key) {
            if at_not_yours(&one) {
                if let Some(line) =
                    Ticket::of(conn, &one).found(state_dir, conn, &prs, self.run.branches, false)?
                {
                    return Err(Error::Refused(line));
                }
            }
        }
        let told = if self.take && claim.own().is_none() {
            Record::all(conn).ok().and_then(|records| {
                let running = Listed::with_mine(&records);
                Claimer {
                    key,
                    claim: &claim,
                    records: &records,
                    running: &running,
                }
                .running_session()
                .cloned()
            })
        } else {
            None
        };
        Ok(Some((claim, told)))
    }
}

struct Handing {
    state_dir: StateDir,
    reg: Arc<Registry>,
    key: String,
    claim: Claim,
    by: Who<'static>,
    now: i64,
    take: bool,
}

struct Handed {
    open_prs: Vec<Pr>,
    kept_prs: Vec<String>,
    plans: Vec<(String, Value)>,
}

impl Handing {
    fn keep(&self, conn: &mut Db) -> Result<Handed, Error> {
        let Self {
            ref state_dir,
            ref reg,
            ref key,
            ref claim,
            by,
            now,
            take,
        } = *self;
        let (key, reg) = (key.as_str(), &**reg);
        let ticket: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        if claimed::Claims(conn).kept(&ticket).as_ref() != Some(claim) {
            return Err(Error::Stale);
        }
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let steps = Ticket::with_steps(conn, &rows);
        let at_not_yours = |one: &str| {
            steps
                .get(one)
                .is_some_and(|ticket| ticket.id() == "not_yours")
        };
        let prs = TicketPrs::read(conn);
        keep::Keep::on(conn).note_del(claimed::NOTE, key)?;
        let freed: Vec<String> = Claims::reach(conn, key)
            .into_iter()
            .filter(|one| Claims::held(conn, one).is_none())
            .collect();
        let open_prs: Vec<Pr> = freed
            .iter()
            .flat_map(|one| prs.of(one).iter().filter(|pr| pr.open()).cloned())
            .collect();
        if take {
            if Claims::held(conn, key).is_none() {
                autofix::FixOwner::set_taken(conn, key, now)?;
            }
            for pr in &open_prs {
                autofix::FixOwner::set_taken(conn, &pr.key(), now)?;
                autofix::FixOwner::clear_held_by(conn, &pr.key())?;
            }
        }
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_work: prw_store::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: false,
                rebase: false,
            },
        };
        for pr in &open_prs {
            pr.back_to_fixing(&mut ctx, &claimed_why(key));
        }
        let (mut kept_prs, mut plans) = (Vec::new(), Vec::new());
        for one in Claims::reach(conn, key) {
            let row = rows
                .iter()
                .find(|row| row["key"] == one.as_str() && row["mine"] == true);
            let (Some(row), Some(ticket), true) = (
                row,
                steps.get(&one),
                at_not_yours(&one) && Claims::held(conn, &one).is_none(),
            ) else {
                continue;
            };
            match Yours::of(&prs, &one) {
                Yours::Open(pr) => {
                    let why = if by == Who::Check {
                        format!("a PR of yours opened: #{}", pr.number)
                    } else {
                        format!("you gave {key} back")
                    };
                    if let Ok(Moved::Moved { .. }) =
                        ticket.advance(conn, reg, StepEvent::PrOpened, &why, by, now)
                    {
                        kept_prs.push(format!("#{}", pr.number));
                    }
                    continue;
                }
                Yours::Ended => continue,
                Yours::Nothing => {}
            }
            let why = format!("you let {key} go");
            if let Ok(Moved::Moved { .. }) =
                ticket.advance(conn, reg, StepEvent::BackOnIt, &why, by, now)
            {
                plans.push((one.clone(), (*row).clone()));
            }
        }
        Ok(Handed {
            open_prs,
            kept_prs,
            plans,
        })
    }

    fn take_message(key: &str, open_prs: &[Pr]) -> String {
        let prs: Vec<String> = open_prs
            .iter()
            .map(|pr| format!("#{}", pr.number))
            .collect();
        if prs.is_empty() {
            format!(
                "PR Watch claimed {key} back. PR Watch plans it again. \
                 Run `ticket-workflow claim-ticket {key}` to take it back."
            )
        } else {
            let list = prs.join(", ");
            format!(
                "PR Watch claimed {key} ({list}) back. PR Watch looks after \
                 {list} again and refuses your PR commands. Run `ticket-workflow claim-ticket {key}` to take it back."
            )
        }
    }
}

#[cfg(test)]
#[path = "tests/claims.rs"]
mod tests;
