use crate::claimer::{Claimer, Sessions};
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
use std::collections::HashSet;
use std::sync::Arc;

use crate::event::StepEvent;
use crate::owedplan::OwedPlans;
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

    pub(crate) fn own_note(conn: &Db, key: &str) -> Result<Option<claimed::Note>, Error> {
        let Ok(ticket) = key.parse::<TicketKey>() else {
            return Ok(None);
        };
        Ok(claimed::Claims(conn)
            .note(&ticket)?
            .filter(claimed::Note::own))
    }

    pub fn list(
        notes: &[(TicketKey, claimed::Note)],
        records: &[Record],
        running: &[String],
    ) -> String {
        let rows: Vec<ClaimRow<'_>> = notes
            .iter()
            .map(|(key, note)| match &note.claim {
                Some(claim) => Self::held_row(key.as_str(), claim, records, running),
                None => ClaimRow::Unreadable { key: key.as_str() },
            })
            .collect();
        ClaimList::format_all(&rows)
    }

    fn held_row<'a>(
        key: &'a str,
        claim: &'a Claim,
        records: &[Record],
        running: &[String],
    ) -> ClaimRow<'a> {
        let named = Claimer {
            key,
            claim,
            records,
            running: &[],
        }
        .name()
        .to_string();
        let at = claim.at.as_str();
        let has_live = records
            .iter()
            .any(|one| one.id.as_str() == named.as_str() && one.state != "ended")
            || running.contains(&named);
        let has_any = records.iter().any(|one| one.id.as_str() == named.as_str());
        ClaimRow::Held {
            key,
            named,
            since: clock::parse(at).map_or_else(|| at.to_string(), clock::long),
            state: ClaimList::state_word(has_live, has_any),
            own: claim.own(),
        }
    }

    pub fn claim_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        holder: Holder,
        now: i64,
    ) -> Result<String, Error> {
        let claiming = self.claiming(reg, key, holder, now)?;
        if let Some(before) = lane.read(|conn| claimed::Claims(conn).kept(&claiming.ticket))? {
            return Ok(ClaimMessage::already_claimed(
                key,
                before.name(),
                &before.at,
            ));
        }
        let closing = lane.write(move |conn| claiming.note_and_move(conn))??;
        self.close_in(lane, &closing);
        Ok(ClaimMessage::claimed_ok(key))
    }

    pub(crate) fn note_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        holder: Holder,
        now: i64,
    ) -> Result<Option<Claiming>, Error> {
        let claiming = self.claiming(reg, key, holder, now)?;
        let before = lane.read(|conn| claimed::Claims(conn).note(&claiming.ticket))??;
        if before.is_some() {
            return Ok(None);
        }
        let noting = claiming.clone();
        lane.write(move |conn| noting.note(conn).map(|_| ()))??;
        Ok(Some(claiming))
    }

    pub(crate) fn move_noted_in(&self, lane: &impl Lane, claiming: Claiming) -> Result<(), Error> {
        let closing = lane.write(move |conn| claiming.move_noted(conn))??;
        self.close_in(lane, &closing);
        Ok(())
    }

    pub(crate) fn drop_note_in(lane: &impl Lane, claiming: Claiming) -> Result<(), Error> {
        lane.write(move |conn| claiming.drop_note(conn))?
    }

    fn claiming(
        &self,
        reg: &Arc<Registry>,
        key: &str,
        holder: Holder,
        now: i64,
    ) -> Result<Claiming, Error> {
        Ok(Claiming {
            state_dir: self.run.state_dir.clone(),
            reg: Arc::clone(reg),
            ticket: key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?,
            claim: Claim {
                holder,
                at: clock::stamp(now),
            },
            now,
        })
    }

    fn close_in(&self, lane: &impl Lane, closing: &[Record]) {
        let TicketRun {
            state_dir,
            sessions,
            programs,
            ..
        } = *self.run;
        let end = prw_sessions::end::End::of(state_dir, sessions, programs);
        for session in closing {
            end.close_in(lane, session).or_log("close ticket session");
        }
    }

    fn ctx<'a>(conn: &'a mut Db, reg: &'a Registry, state_dir: &'a StateDir, now: i64) -> Ctx<'a> {
        Ctx {
            conn,
            reg,
            state_dir,
            now,
            settings: prw_core::config::Settings::of(state_dir),
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
            pictures: PictureShelf::new(),
        }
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

struct ReachedPr {
    pr: Pr,
    card: Option<PullRequest>,
}

struct Reached {
    live: Vec<Record>,
    kept: Arc<Value>,
    keys: Vec<String>,
    prs: Vec<ReachedPr>,
}

#[derive(Clone)]
pub(crate) struct Claiming {
    state_dir: StateDir,
    reg: Arc<Registry>,
    ticket: TicketKey,
    claim: Claim,
    now: i64,
}

impl Claiming {
    fn in_one_write<T>(
        conn: &mut Db,
        work: impl FnOnce(&mut Db) -> Result<T, Error>,
    ) -> Result<T, Error> {
        Db::write_step_in(conn, |conn| conn, work)
    }

    fn note_and_move(&self, conn: &mut Db) -> Result<Vec<Record>, Error> {
        Self::in_one_write(conn, |conn| {
            let reached = self.note(conn)?;
            self.move_reached(conn, &reached)
        })
    }

    fn note(&self, conn: &mut Db) -> Result<Reached, Error> {
        Self::in_one_write(conn, |conn| {
            if claimed::Claims(conn).kept(&self.ticket).is_some() {
                return Err(Error::Stale);
            }
            let reached = self.reached(conn)?;
            keep::Keep::on(conn).note_put(
                claimed::NOTE,
                self.ticket.as_str(),
                &self.claim.note().to_string(),
            )?;
            Ok(reached)
        })
    }

    fn move_noted(&self, conn: &mut Db) -> Result<Vec<Record>, Error> {
        Self::in_one_write(conn, |conn| {
            if !self.is_noted(conn)? {
                return Err(Error::Stale);
            }
            let reached = self.reached(conn)?;
            self.move_reached(conn, &reached)
        })
    }

    fn drop_note(&self, conn: &mut Db) -> Result<(), Error> {
        Self::in_one_write(conn, |conn| {
            if self.is_noted(conn)? {
                keep::Keep::on(conn).note_del(claimed::NOTE, self.ticket.as_str())?;
            }
            Ok(())
        })
    }

    fn is_noted(&self, conn: &Db) -> Result<bool, Error> {
        let note = claimed::Claims(conn).note(&self.ticket)?;
        Ok(note.and_then(|note| note.claim).as_ref() == Some(&self.claim))
    }

    fn reached(&self, conn: &mut Db) -> Result<Reached, Error> {
        let live = Record::live(conn)?;
        let kept = Read::kept_checked(conn)?;
        let keys = ReachPlan::reach(&reach_rows(&read::all(&kept)), self.ticket.as_str());
        let prs = TicketPrs::read_checked_on(conn, &PictureShelf::new())?;
        let ctx = Claims::ctx(conn, &self.reg, &self.state_dir, self.now);
        let prs = keys
            .iter()
            .flat_map(|one| prs.of(one))
            .filter(|pr| pr.open())
            .map(|pr| {
                Ok(ReachedPr {
                    pr: pr.clone(),
                    card: PullRequest::read(&ctx, &pr.key())?,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(Reached {
            live,
            kept,
            keys,
            prs,
        })
    }

    fn caller_session(&self) -> Option<&str> {
        match &self.claim.holder {
            Holder::Session(name) => Some(name.as_str()),
            Holder::Own { by, .. } => Some(by.as_str()),
            Holder::Tool(_) | Holder::Terminal => None,
        }
    }

    fn move_reached(&self, conn: &mut Db, reached: &Reached) -> Result<Vec<Record>, Error> {
        let (reg, key) = (&*self.reg, self.ticket.as_str());
        for one in &reached.keys {
            autofix::FixOwner::clear_taken(conn, one)?;
        }
        let steps = Ticket::with_steps(conn, &read::all(&reached.kept));
        let why = ClaimMessage::claim_why(key, self.claim.own());
        let at_work = reached
            .keys
            .iter()
            .filter_map(|one| steps.get(one))
            .filter(|ticket| ticket.takes(reg, StepEvent::Claimed, BY));
        for ticket in at_work {
            ticket
                .advance(conn, reg, StepEvent::Claimed, &why, BY, self.now)
                .or_log("claim ticket");
        }
        let mut candidates = Vec::new();
        for one in &reached.keys {
            candidates.extend(Ticket::sessions_in(&reached.live, one));
        }
        {
            let mut ctx = Claims::ctx(conn, reg, &self.state_dir, self.now);
            for ReachedPr { pr, card } in &reached.prs {
                autofix::FixOwner::clear_taken(ctx.conn, &pr.key())?;
                candidates.extend(pr.leave_fixing(
                    &mut ctx,
                    card.as_ref(),
                    &reached.live,
                    &ClaimMessage::claimed_why(key),
                ));
            }
        }
        self.split_closing(conn, candidates)
    }

    fn split_closing(&self, conn: &mut Db, candidates: Vec<Record>) -> Result<Vec<Record>, Error> {
        let caller = self.caller_session();
        let outcome = if self.claim.own().is_some() {
            "yielded"
        } else {
            "claimed"
        };
        let mut seen = HashSet::new();
        let mut closing = Vec::new();
        for record in candidates {
            if !seen.insert(record.id.clone()) {
                continue;
            }
            if caller == Some(record.id.as_str()) {
                let unit = if record.pr.is_empty() {
                    record.key.to_string()
                } else {
                    record.pr.clone()
                };
                keep::Keep::on(conn).put_done(
                    &unit,
                    record.id.as_str(),
                    outcome,
                    true,
                    self.now.max(record.began),
                )?;
            } else {
                closing.push(record);
            }
        }
        Ok(closing)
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
            OwedPlans {
                run: self.run,
                reg: self.reg,
                now: self.now,
            }
            .begin_in(lane, one, row)
            .or_log("begin plan");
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
        let told = match note.claim.as_ref().filter(|_| self.take) {
            Some(claim) => Sessions::naming(conn, claim)?
                .claimer(key, claim)
                .running_session()
                .cloned(),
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
            by: _,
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
        let mut ctx = Claims::ctx(conn, reg, state_dir, now);
        for pr in &open_prs {
            pr.back_to_fixing(&mut ctx, &ClaimMessage::claimed_why(key));
        }
        let mut handed = Handed {
            open_prs,
            kept_prs: Vec::new(),
            plans: Vec::new(),
        };
        for one in Claims::reach(conn, key) {
            let row = rows
                .iter()
                .find(|row| row["key"] == one.as_str() && row["mine"] == true);
            let (Some(row), Some(ticket)) = (row, steps.get(&one)) else {
                continue;
            };
            if Claims::held(conn, &one).is_some() {
                continue;
            }
            if !at_not_yours(&one) {
                self.clear_stale_done(conn, &prs, &one, row, ticket, &mut handed.kept_prs)?;
                continue;
            }
            self.hand_not_yours(conn, &prs, &one, row, ticket, &mut handed)?;
        }
        Ok(handed)
    }

    fn clear_stale_done(
        &self,
        conn: &mut Db,
        prs: &TicketPrs,
        one: &str,
        row: &Value,
        ticket: &Ticket,
        kept_prs: &mut Vec<String>,
    ) -> Result<(), Error> {
        if self.note.own() && ticket.id() == "done" && !read::done(row) {
            let yours = Yours::of(prs, one);
            if !matches!(yours, Yours::Ended) {
                crate::restartticket::TicketRestart::clear_stale(&self.state_dir, conn, one, true)?;
                if let Yours::Open(pr) = yours {
                    kept_prs.push(format!("#{}", pr.number));
                }
            }
        }
        Ok(())
    }

    fn hand_not_yours(
        &self,
        conn: &mut Db,
        prs: &TicketPrs,
        one: &str,
        row: &Value,
        ticket: &Ticket,
        handed: &mut Handed,
    ) -> Result<(), Error> {
        let yours = Yours::of(prs, one);
        let open_num = match &yours {
            Yours::Open(pr) => Some(pr.number),
            Yours::Ended | Yours::Nothing => None,
        };
        match GiveBackPlan::hand_step(&self.key, open_num, matches!(yours, Yours::Ended), self.by) {
            HandStep::PrOpened(why) => {
                if let Ok(Moved::Moved { .. }) = ticket.advance(
                    conn,
                    &self.reg,
                    StepEvent::PrOpened,
                    &why,
                    self.by,
                    self.now,
                ) {
                    if let Some(number) = open_num {
                        handed.kept_prs.push(format!("#{number}"));
                    }
                }
            }
            HandStep::BackOnIt(why) => {
                let owes_plan = Claiming::in_one_write(conn, |conn| {
                    let moved = ticket.advance(
                        conn,
                        &self.reg,
                        StepEvent::BackOnIt,
                        &why,
                        self.by,
                        self.now,
                    );
                    let to_plan = matches!(moved, Ok(Moved::Moved { .. }));
                    if to_plan {
                        OwedPlans::owe(conn, one)?;
                    }
                    Ok(to_plan)
                })?;
                if owes_plan {
                    handed.plans.push((one.to_string(), row.clone()));
                }
            }
            HandStep::Skip => {}
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/claims.rs"]
mod tests;
