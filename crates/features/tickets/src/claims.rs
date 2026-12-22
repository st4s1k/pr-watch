use crate::claimer::Claimer;
use crate::read::Read;
use crate::Error;
use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_pr::pictureshelf::PictureShelf;
use prw_pr::request::PullRequest;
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
use std::sync::Arc;

use crate::event::StepEvent;
use crate::prs::{self, Pr, TicketPrs};
use crate::read;
use crate::rules::claims::{
    ClaimList, ClaimMessage, ClaimRow, GiveBackPlan, HandStep, OwnErr, OwnGuard, ReachPlan,
    ReachRow,
};
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const BY: Who = Who::You;

fn reach_rows<'a>(rows: &[&'a Value]) -> Vec<ReachRow<'a>> {
    rows.iter()
        .filter_map(|row| {
            Some(ReachRow {
                key: row["key"].as_str()?,
                parent: row["parent"]["key"].as_str(),
                mine: row["mine"] == true,
            })
        })
        .collect()
}

struct ListedClaim<'a> {
    key: String,
    named: String,
    since: String,
    state: &'static str,
    own: Option<&'a str>,
}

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
        let rows = read::all(&data);
        ReachPlan::reach(&reach_rows(&rows), key)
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
        match OwnGuard::validate_input(key, why) {
            Ok(()) | Err(OwnErr::IsStory) => {}
            Err(OwnErr::BadKey) => return Err(Error::NoJiraKey(key.to_string())),
            Err(OwnErr::EmptyWhy) => {
                return Err(Error::Refused(
                    "yield needs the reason: ticket-workflow yield <KEY> \"<why>\"".into(),
                ))
            }
        }
        let story = lane.read(|conn| {
            let data = Read::kept(conn);
            let rows = read::all(&data);
            ReachPlan::has_children(&reach_rows(&rows), key)
        })?;
        if let Err(OwnErr::IsStory) = OwnGuard::validate_story(story) {
            return Err(Error::Refused(
                "yield takes a subtask or a lone ticket".into(),
            ));
        }
        let holder = Holder::Own {
            by: by.to_string(),
            why: why.to_string(),
        };
        let said = self.claim_in(lane, reg, key, holder, now)?;
        Ok(OwnGuard::reply(key, &said))
    }

    pub fn own_task(conn: &Db, key: &str) -> Option<String> {
        let ticket: TicketKey = key.parse().ok()?;
        claimed::Claims(conn).kept(&ticket)?.own().map(String::from)
    }

    pub fn list(claims: &[(TicketKey, Claim)], records: &[Record], running: &[String]) -> String {
        let rows: Vec<ListedClaim<'_>> = claims
            .iter()
            .map(|(key, claim)| {
                let key_str = key.as_str().to_string();
                let named = Claimer {
                    key: &key_str,
                    claim,
                    records,
                    running: &[],
                }
                .name()
                .to_string();
                let at = claim.at.as_str();
                let since = clock::parse(at).map_or_else(|| at.to_string(), clock::long);
                let has_live = records
                    .iter()
                    .any(|one| one.id.as_str() == named.as_str() && one.state != "ended")
                    || running.iter().any(|one| one == &named);
                let has_any = records.iter().any(|one| one.id.as_str() == named.as_str());
                let state = ClaimList::state_word(has_live, has_any);
                ListedClaim {
                    key: key_str,
                    named,
                    since,
                    state,
                    own: claim.own(),
                }
            })
            .collect();
        let view: Vec<ClaimRow<'_>> = rows
            .iter()
            .map(|row| ClaimRow {
                key: &row.key,
                named: &row.named,
                since: &row.since,
                state: row.state,
                own: row.own,
            })
            .collect();
        ClaimList::format_all(&view)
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
            return Ok(ClaimMessage::already_claimed(
                key,
                before.name(),
                &before.at,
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
        Ok(ClaimMessage::claimed_ok(key))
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
        let live = Record::live(conn)?;
        let kept = Read::kept_checked(conn)?;
        let rows = read::all(&kept);
        let reached = ReachPlan::reach(&reach_rows(&rows), key);
        let prs = TicketPrs::read_checked_on(conn, &PictureShelf::new())?;
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            settings: prw_core::config::Settings::of(state_dir),
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
            pictures: PictureShelf::new(),
        };
        let cards = reached
            .iter()
            .flat_map(|one| prs.of(one))
            .filter(|pr| pr.open())
            .map(|pr| Ok((pr, PullRequest::read(&ctx, &pr.key())?)))
            .collect::<Result<Vec<_>, Error>>()?;
        keep::Keep::on(ctx.conn).note_put(claimed::NOTE, key, &claim.note().to_string())?;
        for one in &reached {
            autofix::FixOwner::clear_taken(ctx.conn, one)?;
        }
        let steps = Ticket::with_steps(ctx.conn, &rows);
        let why = ClaimMessage::claim_why(key, claim.own());
        let mut closing = Vec::new();
        let at_work = reached
            .iter()
            .filter_map(|one| steps.get(one))
            .filter(|ticket| ticket.takes(reg, StepEvent::Claimed, BY));
        for ticket in at_work {
            if let Ok(Moved::Moved { .. }) =
                ticket.advance(ctx.conn, reg, StepEvent::Claimed, &why, BY, now)
            {
                closing.extend(Ticket::sessions_in(&live, ticket.key()));
            }
        }
        for (pr, card) in &cards {
            autofix::FixOwner::clear_taken(ctx.conn, &pr.key())?;
            closing.extend(pr.leave_fixing(
                &mut ctx,
                card.as_ref(),
                &live,
                &ClaimMessage::claimed_why(key),
            ));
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
        let Some((note, told)) = lane.read(|conn| self.read(conn, key, &ticket))?? else {
            return Ok(format!("{key}: nobody claimed it."));
        };
        let handing = Handing {
            state_dir: self.run.state_dir.clone(),
            reg: Arc::clone(self.reg),
            key: key.to_string(),
            take: self.take && !note.own(),
            note,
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
            let open_numbers: Vec<_> = open_prs.iter().map(|pr| pr.number).collect();
            let text = ClaimMessage::take_message(key, &open_numbers);
            if let Err(why) =
                Messenger::of(self.run.state_dir, self.run.claude).send(&session, &text)
            {
                log::action(&format!("{key}: {} was not told: {why}", session.name));
            }
        }
        Ok(GiveBackPlan::reply(key, &kept_prs))
    }

    fn read(
        &self,
        conn: &Db,
        key: &str,
        ticket: &TicketKey,
    ) -> Result<Option<(claimed::Note, Option<Listed>)>, Error> {
        let state_dir = self.run.state_dir;
        let Some(note) = claimed::Claims(conn).note(ticket)? else {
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
        if let Some(line) = GiveBackPlan::ended_refusal(
            key,
            at_not_yours(key),
            matches!(Yours::of(&prs, key), Yours::Ended),
        ) {
            return Err(Error::Refused(line));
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
        let by_session = note
            .claim
            .as_ref()
            .filter(|claim| self.take && matches!(claim.holder, Holder::Session(_)));
        let told = match by_session {
            Some(claim) => {
                let records = Record::all(conn)?;
                let running = Listed::with_mine(&records);
                Claimer {
                    key,
                    claim,
                    records: &records,
                    running: &running,
                }
                .running_session()
                .cloned()
            }
            None => None,
        };
        Ok(Some((note, told)))
    }
}

struct Handing {
    state_dir: StateDir,
    reg: Arc<Registry>,
    key: String,
    note: claimed::Note,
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
            ref note,
            by,
            now,
            take,
        } = *self;
        let (key, reg) = (key.as_str(), &**reg);
        let ticket: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        if claimed::Claims(conn).note(&ticket)?.as_ref() != Some(note) {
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
            settings: prw_core::config::Settings::of(state_dir),
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
            pictures: PictureShelf::new(),
        };
        for pr in &open_prs {
            pr.back_to_fixing(&mut ctx, &ClaimMessage::claimed_why(key));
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
            let yours = Yours::of(&prs, &one);
            let open_num = match &yours {
                Yours::Open(pr) => Some(pr.number),
                Yours::Ended | Yours::Nothing => None,
            };
            match GiveBackPlan::hand_step(key, open_num, matches!(yours, Yours::Ended), by) {
                HandStep::PrOpened(why) => {
                    if let Ok(Moved::Moved { .. }) =
                        ticket.advance(conn, reg, StepEvent::PrOpened, &why, by, now)
                    {
                        if let Some(number) = open_num {
                            kept_prs.push(format!("#{number}"));
                        }
                    }
                }
                HandStep::BackOnIt(why) => {
                    if let Ok(Moved::Moved { .. }) =
                        ticket.advance(conn, reg, StepEvent::BackOnIt, &why, by, now)
                    {
                        plans.push((one.clone(), (*row).clone()));
                    }
                }
                HandStep::Skip => {}
            }
        }
        Ok(Handed {
            open_prs,
            kept_prs,
            plans,
        })
    }
}

#[cfg(test)]
#[path = "tests/claims.rs"]
mod tests;
