use prw_core::log::OrLog;
use prw_core::state::{table_of, State};
use prw_core::table::{TableDef, Who};
use prw_pr::debate::Debate;
use prw_pr::engine::{
    Ctx, PassEnded, StagedUnread, PASS_ENDED, PASS_MARK, PASS_SESSION, PASS_SHORT, PR,
};
use prw_pr::jobs::Job;
use prw_pr::picture::{Mark, Picture};
use prw_pr::readat::ReadAt;
use prw_pr::request::PullRequest;
use prw_sessions::pulse::Pulse;
use prw_sessions::record::Record;
use prw_store::door::{self, Machine, MoveRow, Moved};
use prw_store::keep;
use prw_store::pass::{Pass, PassEvent};
use prw_store::registry::Registry;
use prw_store::shell::{Shell, ShellError};
use prw_store::store::Db;
use prw_types::failure::{refused, stale, Failure};
use prw_types::loads::{Load, Loads};

use crate::act::Act;
use crate::claim::Claim;
use crate::closes::Close;
use crate::goeson::GoesOn;
use crate::holds::Hold;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::rules::pass::{
    ByHand, PassRule, PassStartSnap, BY_HAND, NEWS_NOTE as NEWS, READ_NOTE as READ,
    RESUME_NOTE as RESUME,
};
use crate::runs::{Ended, How, Runs};
use crate::start::Start;
use crate::startfault::StartFault;
use crate::wordsread::WordsRead;
use crate::wrongs::Wrongs;

pub use prw_pr::engine::PASS;

pub(crate) const CARRIED: &str = "carried";

pub(crate) struct Ending {
    pub(crate) version: i64,
    pub(crate) since: i64,
    pub(crate) last: String,
    pub(crate) receipts: Vec<(String, String)>,
    pub(crate) failed: Option<String>,
}

impl Ending {
    pub(crate) fn has(&self, event: PassEvent) -> bool {
        self.receipts.iter().any(|(word, _)| word == event.as_str())
    }

    pub(crate) fn said(&self, event: PassEvent) -> Option<&str> {
        self.receipts
            .iter()
            .find(|(word, _)| word == event.as_str())
            .map(|(_, why)| why.as_str())
    }

    pub(crate) fn carried(&self) -> bool {
        self.said(PassEvent::Verdict) == Some(CARRIED)
    }

    pub(crate) fn receipt(
        &mut self,
        ctx: &mut Ctx,
        key: &str,
        event: PassEvent,
        why: &str,
    ) -> Result<(), Failure> {
        self.version = ReviewPass::of(key)
            .receipt(ctx, event, self.version, why)
            .map_err(|_| refused(format!("{key}: the end was taken over")))?;
        self.receipts.push((event.as_str().into(), why.into()));
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct ReviewPass<'a> {
    key: &'a str,
}

impl<'a> ReviewPass<'a> {
    pub fn of(key: &'a str) -> ReviewPass<'a> {
        ReviewPass { key }
    }

    pub fn key(&self) -> &str {
        self.key
    }

    pub fn keys_in(ctx: &Ctx, state: &str) -> Result<Vec<String>, Failure> {
        Loads::note(Load::PassStates);
        Ok(door::KeyState::list(ctx.conn, ctx.reg, Some(PASS))?
            .into_iter()
            .filter(|kept| kept.state == state)
            .map(|kept| kept.key)
            .collect())
    }

    pub(crate) fn free_in(ctx: &Ctx, state: &str) -> Result<Vec<String>, Failure> {
        let running = ctx.reg.running();
        let mut keys = Self::keys_in(ctx, state)?;
        keys.retain(|key| !running.contains(key));
        Ok(keys)
    }

    pub fn state(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        self.state_in(ctx.conn)
    }

    pub fn state_in(&self, conn: &Db) -> Result<Option<String>, Failure> {
        Ok(door::Kept::read(conn, PASS, self.key)?.map(|kept| kept.state))
    }

    pub fn version(&self, ctx: &Ctx) -> Result<i64, Failure> {
        Ok(door::Kept::read(ctx.conn, PASS, self.key)?.map_or(0, |kept| kept.version))
    }

    pub fn assert_version(&self, ctx: &Ctx, expected: i64) -> Result<(), Failure> {
        let actual = self.version(ctx)?;
        if actual != expected {
            return Err(stale(format!(
                "{}: it changed meanwhile (was v{expected}, now v{actual}): read it again",
                self.key
            )));
        }
        Ok(())
    }

    pub fn advance(&self, ctx: &mut Ctx, event: PassEvent, who: Who) -> Result<Moved, Failure> {
        let moved = Machine::<Pass>::read(ctx.conn, self.key)?
            .advance(event, who)
            .why(event.as_str())
            .job((event == PassEvent::Start).then_some(Job::Review.kind()))
            .send(ctx.conn, ctx.reg, ctx.now)?;
        if event == PassEvent::Resume {
            Claim::refresh(ctx.conn, self.key, ctx.now)?;
        }
        if matches!(
            event,
            PassEvent::Start | PassEvent::Resume | PassEvent::Again | PassEvent::End
        ) {
            Pulse::beat_owner(ctx.conn, self.key, ctx.now)?;
        }
        Ok(moved)
    }

    pub fn queue(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.queue_pass(ctx)?;
        self.enter_review(ctx)
    }

    pub(crate) fn queue_unread(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.queue_pass(ctx)
    }

    pub fn queue_short(&self, ctx: &mut Ctx, short: &str) -> Result<(), Failure> {
        self.queue_pass(ctx)?;
        keep::Keep::on(ctx.conn).note_put(PASS_SHORT, self.key, short)
    }

    fn queue_pass(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        door::Kept::forget(ctx.conn, PASS, self.key)?;
        for kind in [PASS_SESSION, BY_HAND, RESUME, NEWS, PASS_SHORT] {
            keep::Keep::on(ctx.conn).note_del(kind, self.key)?;
        }
        self.advance(ctx, PassEvent::Queue, Who::App).map(|_| ())
    }

    fn enter_review(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, self.key)?;
        if pr.is_waiting() && !ctx.picture(self.key)?.mine {
            pr.start_review(ctx, Who::App, "a pass is queued")?;
        }
        Ok(())
    }

    pub fn session(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        self.session_in(ctx.conn)
    }

    pub fn session_in(&self, conn: &Db) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(PASS_SESSION, self.key)
    }

    pub fn set_session(&self, ctx: &mut Ctx, id: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(PASS_SESSION, self.key, id)
    }

    pub fn started(&self, ctx: &mut Ctx, id: &str, by_hand: ByHand) -> Result<(), Failure> {
        let key = self.key;
        let picture = ctx.picture(key)?;
        let before = keep::Keep::on(ctx.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<Mark>(&mark).ok())
            .unwrap_or_default();
        let known_at = Self::known_at(ctx, &picture)?;
        let head_str = picture.head_str().to_string();
        for one in Wrongs::resolved_unchanged(&before, &head_str, &picture.resolved) {
            crate::wrongs::Wrong {
                pr: key,
                head: &head_str,
                finding: &one.text,
                how: "resolved by the author",
            }
            .add(ctx.conn, ctx.now);
        }
        let resolved_ids = picture
            .resolved
            .into_iter()
            .chain(picture.others_resolved)
            .map(|one| one.id)
            .collect();
        let snap = PassStartSnap {
            session_id: id.into(),
            resolved_ids,
            by_hand,
            known_at,
        };
        let decision = match picture.head {
            Some(head) => PassRule::decide_started(
                &ReadAt {
                    head,
                    version: 0,
                    value: snap,
                },
                key,
            ),
            None => PassRule::decide_started_without_head(&snap, key),
        };
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        WordsRead::of(key).forget(ctx.conn)?;
        PlanLimit::forget(ctx.conn, key)?;
        Ok(())
    }

    fn known_at(ctx: &Ctx, picture: &Picture) -> Result<i64, Failure> {
        if picture.mine {
            return Ok(ctx.now);
        }
        let read_at = keep::Keep::on(ctx.conn).picture_at(PR, &picture.key)?;
        Ok(read_at.map_or(ctx.now, |read_at| read_at.min(ctx.now)))
    }

    pub fn head_read(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get(READ, self.key)
    }

    pub fn asked(&self, ctx: &Ctx) -> Result<ByHand, Failure> {
        let note = keep::Keep::on(ctx.conn).note_get(BY_HAND, self.key)?;
        Ok(ByHand::of_note(note.as_deref()))
    }

    pub fn by_hand(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(self.asked(ctx)? != ByHand::No)
    }

    pub fn ended_on(&self, ctx: &mut Ctx, head: &str) -> Result<(), Failure> {
        self.finish_cleanup(ctx, Some(head))
    }

    pub fn ended_unreviewed(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.finish_cleanup(ctx, None)
    }

    pub fn stopped_on(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let head = match ctx.picture(self.key) {
            Ok(picture) if picture.mine => Some(
                self.head_read(ctx)?
                    .unwrap_or_else(|| picture.head_str().to_string()),
            ),
            _ => None,
        };
        self.finish_cleanup(ctx, head.as_deref())
    }

    fn finish_cleanup(&self, ctx: &mut Ctx, head: Option<&str>) -> Result<(), Failure> {
        let key = self.key;
        let has_short = keep::Keep::on(ctx.conn)
            .note_get(PASS_SHORT, key)?
            .is_some();
        let decision = PassRule::decide_finish_cleanup(key, has_short, head);
        if decision.actions.first().copied() == Some(true) {
            return Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(ctx.conn, &decision.changes)
            .map(|_| ())
            .map_err(ShellError::into_failure);
        }
        StagedUnread::clear(ctx.conn, key)?;
        let began = keep::Keep::on(ctx.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<Mark>(&mark).ok())
            .map(|mark| mark.at);
        Debate::of(key).pass_ended(ctx.conn, began.as_deref())?;
        if let Some(head) = head {
            PassEnded::keep(ctx.conn, key, head, ctx.now)?;
        }
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map(|_| ())
        .map_err(ShellError::into_failure)
    }

    pub fn news_put(&self, ctx: &mut Ctx, since: &Mark) -> Result<(), Failure> {
        let kept = serde_json::to_string(since).unwrap_or_default();
        keep::Keep::on(ctx.conn).note_put(NEWS, self.key, &kept)
    }

    pub fn news(&self, ctx: &Ctx) -> Result<Option<Mark>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(NEWS, self.key)?
            .map(|kept| serde_json::from_str(&kept).unwrap_or_default()))
    }

    pub fn ended_head(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get(PASS_ENDED, self.key)
    }

    pub(crate) fn resume_next(
        &self,
        ctx: &mut Ctx,
        goes_on: Option<&GoesOn>,
    ) -> Result<(), Failure> {
        match goes_on {
            Some(goes_on) => keep::Keep::on(ctx.conn).note_put(RESUME, self.key, goes_on.note()),
            None => keep::Keep::on(ctx.conn).note_del(RESUME, self.key),
        }
    }

    pub fn resumes_next(&self, ctx: &Ctx, background: bool) -> Result<bool, Failure> {
        match self.goes_on(ctx)? {
            None => Ok(false),
            Some(GoesOn::First) => Ok(true),
            Some(GoesOn::After(key)) => Ok(!ReviewPass::of(&key).can_start(ctx, background)?),
            Some(GoesOn::AfterNextEnd) => self.another_ended_since_pause(ctx),
        }
    }

    fn another_ended_since_pause(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let Some(kept) = door::Kept::read(ctx.conn, PASS, self.key)? else {
            return Ok(false);
        };
        let Some(pause) = MoveRow::newest(ctx.conn, PASS, self.key, PassEvent::Pause.as_str())?
        else {
            return Ok(false);
        };
        let queue = Start::queue_of(ctx, self.key);
        let ended = |one: &MoveRow| {
            one.tbl == PASS
                && !one.refused
                && matches!(Pass::parse(&one.from), Some(Pass::Running | Pass::Ending))
                && Pass::parse(&one.to) == Some(Pass::Ended)
        };
        Ok(MoveRow::since(ctx.conn, kept.since)?.iter().any(|one| {
            one.id > pause.id
                && one.key != self.key
                && ended(one)
                && Start::queue_of(ctx, &one.key) == queue
        }))
    }

    pub(crate) fn goes_on(&self, ctx: &Ctx) -> Result<Option<GoesOn>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(RESUME, self.key)?
            .map(GoesOn::of_note))
    }

    pub fn goes_on_next(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(self.goes_on(ctx)? == Some(GoesOn::First))
    }

    pub fn paused_by_you(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(
            MoveRow::newest(ctx.conn, PASS, self.key, PassEvent::Pause.as_str())?
                .is_some_and(|moved| moved.by == Who::You.word()),
        )
    }

    pub(crate) fn lost_while_you_paused(
        &self,
        ctx: &Ctx,
        session: Option<&Record>,
    ) -> Result<bool, Failure> {
        let just_resumed = MoveRow::last(ctx.conn, PASS, self.key)?
            .is_some_and(|moved| moved.event == PassEvent::Resume.as_str());
        if !just_resumed || !self.paused_by_you(ctx)? {
            return Ok(false);
        }
        let Some(kept) = door::Kept::read(ctx.conn, PASS, self.key)? else {
            return Ok(false);
        };
        let resumed_at = kept.since;
        Ok(session
            .is_none_or(|session| session.state == "ended" && session.last_sign() <= resumed_at))
    }

    pub fn waits_to_try_again(&self, ctx: &Ctx, background: bool) -> Result<bool, Failure> {
        Ok(self.can_start(ctx, background)?
            && Entry::get(ctx.conn, self.key)?.is_some_and(|entry| entry.retry))
    }

    pub(crate) fn can_start(&self, ctx: &Ctx, background: bool) -> Result<bool, Failure> {
        Ok(self.state(ctx)?.as_deref() == Some("queued")
            && Entry::get(ctx.conn, self.key)?.is_some_and(|entry| entry.may_start(background))
            && !Hold::kept(ctx.conn, self.key)?.iter().any(Hold::is_long)
            && !StartFault::read(ctx, self.key)?.is_some_and(|fault| fault.stands())
            && Act::pr_reads(ctx, self.key))
    }

    pub(crate) fn standing_claim(
        &self,
        ctx: &mut Ctx,
        background: bool,
    ) -> Result<Option<Claim>, Failure> {
        let Some(claim) = Claim::held(ctx.conn, self.key, ctx.now)? else {
            return Ok(None);
        };
        let no_start_follows = matches!(self.state(ctx)?.as_deref(), Some("queued" | "ended"))
            && !self.end_pending(ctx)
            && !self.can_start(ctx, background)?;
        if no_start_follows {
            claim.release_if_ended(ctx, self.key)
        } else {
            Ok(Some(claim))
        }
    }
}

impl ReviewPass<'_> {
    pub(crate) fn ending(&self, ctx: &Ctx) -> Result<Option<Ending>, Failure> {
        let machine = Machine::<Pass>::read(ctx.conn, self.key())?;
        let Some(row) = machine
            .row()
            .filter(|_| machine.state() == Some(Pass::Ending))
        else {
            return Ok(None);
        };
        let moves = MoveRow::after_last(ctx.conn, PASS, self.key(), PassEvent::End.as_str())?;
        let last = moves.last();
        Ok(Some(Ending {
            version: row.version,
            since: row.since,
            last: last
                .map_or(PassEvent::End.as_str(), |one| one.event.as_str())
                .into(),
            receipts: moves
                .iter()
                .filter(|one| {
                    matches!(
                        PassEvent::parse(&one.event),
                        Some(
                            PassEvent::LockOff
                                | PassEvent::Verdict
                                | PassEvent::Note
                                | PassEvent::Mark
                        )
                    )
                })
                .map(|one| (one.event.clone(), one.why.clone()))
                .collect(),
            failed: last
                .filter(|one| one.event == PassEvent::Fail.as_str())
                .map(|one| one.why.clone()),
        }))
    }

    pub(crate) fn receipt(
        &self,
        ctx: &mut Ctx,
        event: PassEvent,
        version: i64,
        why: &str,
    ) -> Result<i64, Failure> {
        let machine = Machine::<Pass>::read(ctx.conn, self.key())?;
        match machine
            .advance(event, Who::App)
            .why(why)
            .pinned(Some(version))
            .send(ctx.conn, ctx.reg, ctx.now)?
        {
            Moved::Moved { version, .. } | Moved::Same { version, .. } => Ok(version),
        }
    }

    pub(crate) fn keep_run(&self, ctx: &mut Ctx, claim: &Claim) {
        let findings = Runs::posted(ctx.conn, self.key()).unwrap_or_default();
        Runs::end(
            ctx,
            self.key(),
            &Ended {
                session: &claim.session,
                head: &claim.head,
                private: false,
                how: How::Finished { findings },
            },
        )
        .or_log("end review run");
    }

    pub fn end_pending(&self, ctx: &Ctx) -> bool {
        self.ending(ctx)
            .ok()
            .flatten()
            .is_some_and(|ending| ending.failed.is_none())
    }

    pub fn end_waiting(&self, ctx: &Ctx) -> Option<String> {
        let ending = self.ending(ctx).ok().flatten()?;
        Some(match ending.failed {
            None => "pass end: posting, not finished".into(),
            Some(line) => format!("pass end: failed, {line}"),
        })
    }

    pub(crate) fn done(&self, ctx: &mut Ctx, session: &str) -> Result<bool, Failure> {
        let by = match self.state(ctx)?.as_deref() {
            Some("running") => Who::Session(session),
            Some("ending") => Who::App,
            _ => return Ok(false),
        };
        self.advance(ctx, PassEvent::Done, by)?;
        Ok(true)
    }

    pub(crate) fn settle(&self, ctx: &mut Ctx, session: &str, head: &str) -> Result<(), Failure> {
        if self.done(ctx, session)? {
            WordsRead::of(self.key).onto_mark(ctx.conn)?;
            self.ended_on(ctx, head)?;
            Close::pass_ended(ctx, self.key())?;
            let posted = Runs::posted(ctx.conn, self.key())?;
            self.review_over(ctx, posted)?;
        }
        Ok(())
    }

    fn review_over(&self, ctx: &mut Ctx, posted_count: usize) -> Result<(), Failure> {
        let Ok(pr) = PullRequest::load(ctx, self.key()) else {
            return Ok(());
        };
        let mine = ctx.picture(self.key())?.mine;
        let kept = pr.kept();
        if let Some(word) =
            PassRule::review_over_word(pr.is_in_review(), &kept.job, mine, posted_count)
        {
            PullRequest::done(ctx, self.key(), word, &kept.job)?;
        } else if pr.is_your_call() && !mine {
            pr.leave_a_settled_call(ctx)?;
        }
        Ok(())
    }
}

pub fn register(registry: &mut Registry) {
    registry.add(table());
}

fn table() -> TableDef {
    table_of::<Pass>()
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
