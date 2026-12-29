use prw_core::log;
use prw_core::state::State;
use prw_core::table::{Owner, Who};
use prw_store::door::{self, Kept, Machine, Moved};
use prw_store::keep;
use prw_store::prjob::{Enqueued, PrWork};
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, stale, usage, Failure};
use prw_types::loads::{Load, Loads};

use crate::engine::{
    Answer, Ctx, PrGate, PushNote, StagedMessage, Start, PR, PUSH_NOTE, STAGED_MESSAGE,
    STOPPED_FROM,
};
use crate::event::PrEvent;
use crate::items::ItemRow;
use crate::jobs::Job;
use crate::picture::Picture;
use crate::pr::Pr;
use crate::rules::request::{
    AskChangeSnap, DoneSnap, DoneVerdict, EnterSnap, MarkReadySnap, PushNowSnap, QuietSnap,
    ReleaseHeldSnap, RequestAction, RequestRule, ResumeSnap, SettledCallSnap, StopSnap,
};

pub struct PullRequest {
    machine: Machine<Pr>,
    state: Pr,
    kept: Kept,
}

impl PullRequest {
    pub fn load(ctx: &Ctx, key: &str) -> Result<PullRequest, Failure> {
        PullRequest::read(ctx, key)?
            .ok_or_else(|| refused(format!("{key} has no state kept: send its picture first")))
    }

    pub fn read(ctx: &Ctx, key: &str) -> Result<Option<PullRequest>, Failure> {
        door::Kept::read(ctx.conn, PR, key)?
            .map(|kept| PullRequest::of(key, kept))
            .transpose()
    }

    fn of(key: &str, kept: Kept) -> Result<PullRequest, Failure> {
        let machine = Machine::of(key, Some(kept.clone()));
        match machine.state() {
            Some(state) => Ok(PullRequest {
                machine,
                state,
                kept,
            }),
            None => Err(refused(format!(
                "{key} is in {}, no state of the PR table",
                kept.state.as_str()
            ))),
        }
    }

    pub fn is_open_at(ctx: &Ctx, key: &str) -> bool {
        PullRequest::load(ctx, key).is_ok_and(|pr| pr.is_open())
    }

    pub fn key(&self) -> &str {
        self.machine.key()
    }

    pub fn state(&self) -> Pr {
        self.state
    }

    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    pub fn into_kept(self) -> Kept {
        self.kept
    }

    pub fn version(&self) -> i64 {
        self.kept.version
    }

    pub fn assert_version(ctx: &Ctx, key: &str, expected: i64) -> Result<(), Failure> {
        let actual = door::Kept::read(ctx.conn, PR, key)?.map_or(0, |kept| kept.version);
        if actual != expected {
            return Err(stale(format!(
                "{key}: it changed meanwhile (was v{expected}, now v{actual}): read it again"
            )));
        }
        Ok(())
    }

    pub fn id(&self) -> &'static str {
        self.state.id()
    }

    fn runs(&self, job: Job) -> bool {
        self.state == job.state() && Job::of_id(&self.kept().job) == Some(job)
    }

    pub fn is_fixing(&self) -> bool {
        self.runs(Job::Fix)
    }

    pub fn is_pushing(&self) -> bool {
        self.runs(Job::Push)
    }

    pub fn is_rebasing(&self) -> bool {
        self.runs(Job::Rebase)
    }

    pub fn is_solving_conflict(&self) -> bool {
        self.runs(Job::Conflict)
    }

    pub fn is_checking(&self) -> bool {
        self.runs(Job::Check)
    }

    pub fn is_merging(&self) -> bool {
        self.runs(Job::Merge)
    }

    pub fn is_merge_refused(&self) -> bool {
        self.state == Pr::MergeRefused
    }

    pub fn is_open(&self) -> bool {
        !self.state.has_ended()
    }

    pub fn is_in_review(&self) -> bool {
        self.state == Pr::InReview
    }

    pub fn is_waiting(&self) -> bool {
        self.state.is_waiting()
    }

    pub fn is_held(&self) -> bool {
        self.state == Pr::Held
    }

    pub fn is_your_call(&self) -> bool {
        self.state == Pr::YourCall
    }

    pub fn is_stopped(&self) -> bool {
        self.state == Pr::Stopped
    }

    pub fn is_waiting_for_gate(&self) -> bool {
        self.state == Pr::WaitingForGate
    }

    pub fn gate(&self, ctx: &Ctx) -> Result<Option<PrGate>, Failure> {
        PrGate::read(ctx.conn, self.key())
    }

    pub fn hold_for_gate(
        &self,
        ctx: &mut Ctx,
        resume_to: Pr,
        limit: &str,
        until: i64,
    ) -> Result<Answer, Failure> {
        let gate = PrGate {
            resume_to: resume_to.id().to_string(),
            limit: limit.to_string(),
            until,
        };
        if self.state == Pr::WaitingForGate {
            PrGate::keep(ctx.conn, self.key(), &gate)?;
            return Ok(Answer::new(self.key(), Pr::WaitingForGate.id()));
        }
        let why = format!(
            "waiting for {limit} {}",
            PrGate::until_words(until, ctx.now)
        );
        let answer = self.enter(ctx, Pr::WaitingForGate, Who::App, &why)?;
        PrGate::keep(ctx.conn, self.key(), &gate)?;
        Ok(answer)
    }

    pub fn left(&self, ctx: &Ctx) -> Result<Option<Pr>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(STOPPED_FROM, self.key())?
            .and_then(|id| Pr::parse(&id)))
    }

    pub fn forget_stopped(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(STOPPED_FROM, key)
    }

    pub fn stop(&self, ctx: &mut Ctx) -> Result<Pr, Failure> {
        let gate_resume = if self.state == Pr::WaitingForGate {
            self.gate(ctx)?.and_then(|gate| gate.resume_state())
        } else {
            None
        };
        let decision = RequestRule::stop(&StopSnap {
            key: self.key(),
            state: self.state,
            gate_resume,
            version: self.version(),
            table: ctx.table()?,
        })?;
        self.apply_decision(ctx, &decision)?;
        Ok(Pr::Stopped)
    }

    pub fn resume(&self, ctx: &mut Ctx) -> Result<Pr, Failure> {
        let left = if self.state == Pr::WaitingForGate {
            self.gate(ctx)?.and_then(|gate| gate.resume_state())
        } else {
            self.left(ctx)?
        };
        let (target, decision) = RequestRule::resume(&ResumeSnap {
            key: self.key(),
            state: self.state,
            left,
            version: self.version(),
            table: ctx.table()?,
        })?;
        self.apply_decision(ctx, &decision)?;
        Ok(target)
    }

    pub fn owner_gone(&self, ctx: &Ctx, ticket: &str) -> Result<bool, Failure> {
        let keep = keep::Keep::on(ctx.conn);
        let key = self.key();
        match self.state.def().owner {
            Owner::Session(kind) => Ok(!keep.session_lives(kind.word(), ticket, key)?
                && keep.session_began(kind.word(), ticket, key, self.kept().since)?),
            Owner::App
            | Owner::You
            | Owner::Github
            | Owner::Teammates
            | Owner::Itself
            | Owner::Nobody => Ok(false),
        }
    }

    pub fn picture(&self, ctx: &Ctx) -> Result<Picture, Failure> {
        ctx.picture(self.key())
    }

    pub fn leave_a_settled_call(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        if !self.is_your_call() {
            return Ok(());
        }
        let mut picture = self.picture(ctx)?;
        picture.findings =
            u32::try_from(ItemRow::open_findings(ctx, self.key())?.len()).unwrap_or(u32::MAX);
        let decision = RequestRule::leave_a_settled_call(&SettledCallSnap {
            key: self.key(),
            state: self.state,
            why: &self.kept().why,
            version: self.version(),
            picture: &picture,
            table: ctx.table()?,
        });
        let _ = self.apply_decision(ctx, &decision)?;
        Ok(())
    }

    pub fn moved_by(&self, picture: &Picture) -> Option<Pr> {
        self.state.moved_by(picture)
    }

    pub fn enter(&self, ctx: &mut Ctx, to: Pr, who: Who, why: &str) -> Result<Answer, Failure> {
        let static_who = match who {
            Who::You => Some(Who::You),
            Who::App => Some(Who::App),
            Who::Check => Some(Who::Check),
            Who::Session("") => Some(Who::ANY_SESSION),
            Who::Session(_) => None,
        };
        let moved = if let Some(by) = static_who {
            let decision = RequestRule::enter(&EnterSnap {
                key: self.key(),
                from: self.state,
                to,
                who: by,
                why,
                version: self.version(),
                table: ctx.table()?,
            });
            self.commit_changes(ctx, &decision.changes)?
        } else {
            let event = PrEvent::between(ctx.table()?, self.state.id(), to.id(), who)
                .unwrap_or_else(|| PrEvent::entering(to));
            self.machine
                .advance(event, who)
                .pinned(Some(self.machine.version()))
                .why(why)
                .job(Job::kind_in(to))
                .send(ctx.conn, ctx.reg, ctx.now)?
        };
        let answer = answer_of(self.key(), to, moved);
        if answer.moved {
            self.entered(ctx, to)?;
        }
        Ok(answer)
    }

    pub fn first_seen(ctx: &mut Ctx, key: &str, first: PrEvent, to: Pr) -> Result<Answer, Failure> {
        let moved = Machine::<Pr>::of(key, None)
            .advance(first, Who::Check)
            .pinned(Some(0))
            .why(first.as_str())
            .job(Job::kind_in(to))
            .send(ctx.conn, ctx.reg, ctx.now)?;
        Ok(answer_of(key, to, moved))
    }

    pub fn move_to_quiet(&self, ctx: &mut Ctx) -> Result<Answer, Failure> {
        let pic = self.picture(ctx)?;
        let (to, decision) = RequestRule::move_to_quiet(&QuietSnap {
            key: self.key(),
            state: self.state,
            version: self.version(),
            picture: &pic,
            table: ctx.table()?,
        })?;
        let Some(to) = to else {
            return Ok(Answer::new(self.key(), "held"));
        };
        self.apply_for_answer(ctx, to, &decision)
    }

    pub fn release_held(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        if !self.is_held() {
            return Ok(Answer::new(self.key(), self.state.id()));
        }
        let static_who = match who {
            Who::You => Some(Who::You),
            Who::App => Some(Who::App),
            Who::Check => Some(Who::Check),
            Who::Session("") => Some(Who::ANY_SESSION),
            Who::Session(_) => None,
        };
        if let Some(by) = static_who {
            let decision = RequestRule::release_held(&ReleaseHeldSnap {
                key: self.key(),
                state: self.state,
                version: self.version(),
                who: by,
                why,
                table: ctx.table()?,
            });
            if let Some(decision) = decision {
                return self.apply_for_answer(ctx, Pr::InReview, &decision);
            }
            return Ok(Answer::new(self.key(), self.state.id()));
        }
        keep::Keep::on(ctx.conn).note_del(crate::engine::HELD_ASKED, self.key())?;
        self.enter(ctx, Pr::InReview, who, why)
    }

    pub fn start_review(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::InReview, who, why)
    }

    pub fn fix_again(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::Fixing, who, why)
    }

    pub fn fall_behind(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::BehindMain, who, why)
    }

    pub fn push_now(&self, ctx: &mut Ctx, why: &str) -> Result<Answer, Failure> {
        let (to, decision) = RequestRule::push_now(&PushNowSnap {
            key: self.key(),
            state: self.state,
            job: &self.kept().job,
            version: self.version(),
            why,
            table: ctx.table()?,
        });
        if let Some(to) = to {
            return self.apply_for_answer(ctx, to, &decision);
        }
        let mut answer = Answer::new(self.key(), self.id());
        if let Some(RequestAction::StartJob(start)) = decision.actions.first().cloned() {
            answer.start = Some(start);
        }
        Ok(answer)
    }

    pub fn mark_ready(&self, ctx: &mut Ctx, why: &str) -> Result<Answer, Failure> {
        let pic = self.picture(ctx)?;
        let Some((to, decision)) = RequestRule::mark_ready(&MarkReadySnap {
            key: self.key(),
            state: self.state,
            version: self.version(),
            picture: &pic,
            why,
            table: ctx.table()?,
        }) else {
            return Ok(Answer::new(self.key(), self.id()));
        };
        self.apply_for_answer(ctx, to, &decision)
    }

    pub(crate) fn entered(&self, ctx: &mut Ctx, to: Pr) -> Result<(), Failure> {
        if to != Pr::WaitingForGate {
            PrGate::clear(ctx.conn, self.key())?;
        }
        match to {
            Pr::Reworking => keep::Keep::on(ctx.conn).clear_change(self.key()),
            Pr::Merged | Pr::Closed => {
                crate::items::PrItem::close_all(ctx, self.key())?;
                PullRequest::forget_stopped(ctx, self.key())?;
                PullRequest::forget_unsent(ctx, self.key())
            }
            Pr::Draft
            | Pr::InReview
            | Pr::Fixing
            | Pr::ChecksRunning
            | Pr::WaitsForApproval
            | Pr::ReadyToMerge
            | Pr::Pushing
            | Pr::Staged
            | Pr::YourCall
            | Pr::Held
            | Pr::BehindMain
            | Pr::ConflictsWithMain
            | Pr::CheckFailing
            | Pr::Stopped
            | Pr::WaitingForGate
            | Pr::Merging
            | Pr::MergeRefused => Ok(()),
        }
    }

    pub fn ask_change(ctx: &mut Ctx, key: &str, why: &str) -> Result<Answer, Failure> {
        let pr = PullRequest::load(ctx, key)?;
        let state_word = ctx.word(&pr.kept().state);
        let picture = pr.picture(ctx)?;
        let (to, decision) = RequestRule::ask_change(&AskChangeSnap {
            key,
            state: pr.state(),
            state_word: &state_word,
            version: pr.version(),
            picture: &picture,
            why,
            now: ctx.now,
            table: ctx.table()?,
        })?;
        let answer = if let Some(to) = to {
            pr.apply_for_answer(ctx, to, &decision)?
        } else {
            let mut answer = Answer::new(key, pr.id());
            for action in &decision.actions {
                match action {
                    RequestAction::PutChange { key, why, now } => {
                        keep::Keep::on(ctx.conn).put_change(key, why, *now)?;
                    }
                    RequestAction::SayWhy(text) => answer.why.clone_from(text),
                    RequestAction::Entered(_)
                    | RequestAction::TakeWaiting
                    | RequestAction::PutDone { .. }
                    | RequestAction::StartJob(_) => {}
                }
            }
            answer
        };
        Ok(answer)
    }

    pub fn done(ctx: &mut Ctx, key: &str, word: &str, job: &str) -> Result<Answer, Failure> {
        PullRequest::done_because(ctx, key, word, job, None)
    }

    pub fn done_because(
        ctx: &mut Ctx,
        key: &str,
        word: &str,
        job: &str,
        because: Option<&str>,
    ) -> Result<Answer, Failure> {
        let pr = PullRequest::load(ctx, key)?;
        let (kept, state) = (pr.kept(), pr.state());
        let state_word = ctx.word(&kept.state);
        let done_state = keep::Keep::on(ctx.conn).done_state(key, job)?;
        let picture = ctx.picture(key)?;
        match RequestRule::done_because(&DoneSnap {
            key,
            state,
            state_word: &state_word,
            kept_job: &kept.job,
            version: pr.version(),
            word,
            job,
            because,
            done_state,
            picture: &picture,
            now: ctx.now,
            table: ctx.table()?,
        })? {
            DoneVerdict::AlreadyDone(answer) => Ok(answer),
            DoneVerdict::KeptWaiting(answer) => {
                keep::Keep::on(ctx.conn).put_done(key, job, word, false, ctx.now)?;
                Ok(answer)
            }
            DoneVerdict::Move { to, decision } => pr.apply_for_answer(ctx, to, &decision),
        }
    }

    fn commit_changes(
        &self,
        ctx: &mut Ctx,
        changes: &[prw_store::decision::Change],
    ) -> Result<Moved, Failure> {
        let moved = Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, changes)
        .map_err(ShellError::into_failure)?;
        Ok(moved.into_iter().next().unwrap_or(Moved::Same {
            state: self.id().into(),
            version: self.version(),
        }))
    }

    fn apply_decision(
        &self,
        ctx: &mut Ctx,
        decision: &prw_store::decision::Decision<RequestAction>,
    ) -> Result<Moved, Failure> {
        let moved = self.commit_changes(ctx, &decision.changes)?;
        if matches!(moved, Moved::Moved { .. }) {
            for action in &decision.actions {
                if let RequestAction::Entered(to) = action {
                    self.entered(ctx, *to)?;
                }
            }
        }
        Ok(moved)
    }

    fn apply_for_answer(
        &self,
        ctx: &mut Ctx,
        to: Pr,
        decision: &prw_store::decision::Decision<RequestAction>,
    ) -> Result<Answer, Failure> {
        let moved = self.commit_changes(ctx, &decision.changes)?;
        let mut answer = answer_of(self.key(), to, moved);
        if !answer.moved {
            return Ok(answer);
        }
        for action in &decision.actions {
            match action {
                RequestAction::Entered(dest) => self.entered(ctx, *dest)?,
                RequestAction::PutChange { key, why, now } => {
                    if to != Pr::Reworking {
                        keep::Keep::on(ctx.conn).put_change(key, why, *now)?;
                    }
                }
                RequestAction::PutDone {
                    key,
                    job,
                    word,
                    taken,
                    now,
                } => {
                    keep::Keep::on(ctx.conn).put_done(key, job, word, *taken, *now)?;
                }
                RequestAction::TakeWaiting => {
                    PullRequest::take_waiting(ctx, self.key(), &mut answer)?;
                }
                RequestAction::StartJob(_) | RequestAction::SayWhy(_) => {}
            }
        }
        Ok(answer)
    }

    pub fn take_waiting(ctx: &mut Ctx, key: &str, answer: &mut Answer) -> Result<(), Failure> {
        while let Some(start) = answer.start.clone() {
            let Some(word) = keep::Keep::on(ctx.conn).waiting_done(key, &start.job)? else {
                return Ok(());
            };
            let taken = PullRequest::done(ctx, key, &word, &start.job)?;
            answer.state = taken.state;
            answer.moved = true;
            answer.start = taken.start;
        }
        Ok(())
    }

    fn forget_unsent(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Replies::on(ctx.conn).ended(ctx.reg, key, ctx.now)?;
        keep::Keep::on(ctx.conn).clear_staged(key)?;
        PushNote::clear(ctx.conn, key)?;
        StagedMessage::clear(ctx.conn, key)
    }

    pub fn sweep_unsent(ctx: &mut Ctx) -> Result<(), Failure> {
        let table = ctx.reg.table(PR).ok_or_else(|| usage("no table pr"))?;
        let mut keys = keep::Keep::on(ctx.conn).keys_with_unsent()?;
        for kind in [PUSH_NOTE, STAGED_MESSAGE] {
            keys.extend(
                keep::Keep::on(ctx.conn)
                    .notes(kind)?
                    .into_iter()
                    .map(|(key, _)| key),
            );
        }
        keys.sort();
        keys.dedup();
        for key in keys {
            let ended = door::Kept::read(ctx.conn, PR, &key)?
                .and_then(|kept| table.state(&kept.state).map(|state| state.end))
                .unwrap_or(false);
            if ended {
                PullRequest::forget_unsent(ctx, &key)?;
            }
        }
        Ok(())
    }

    pub fn open_keys(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        Loads::note(Load::OpenKeys);
        let table = ctx.table()?;
        Ok(door::KeyState::list(ctx.conn, ctx.reg, Some(PR))?
            .into_iter()
            .filter(|kept| table.state(&kept.state).is_some_and(|state| !state.end))
            .map(|kept| kept.key)
            .collect())
    }

    pub fn free_keys(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        let running = ctx.reg.running();
        let mut keys = PullRequest::open_keys(ctx)?;
        keys.retain(|key| !running.contains(key));
        Ok(keys)
    }

    pub fn each(
        ctx: &mut Ctx,
        keys: &[String],
        mut work: impl FnMut(&mut Ctx, &str) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        for key in keys {
            match work(ctx, key) {
                Err(why) if why.store => return Err(why),
                Err(why) => log::action(&format!("{key}: {}", why.line)),
                Ok(()) => {}
            }
        }
        Ok(())
    }

    pub fn handed_over(ctx: &Ctx, key: &str, work: PrWork) -> Option<Enqueued> {
        let handed = ctx.reg.hand_over(key, work)?;
        if handed == Enqueued::Started {
            log::action(&format!("{key}: {} started", work.word()));
        }
        Some(handed)
    }
}

fn answer_of(key: &str, to: Pr, moved: Moved) -> Answer {
    let mut answer = Answer::new(key, to.id());
    if let Moved::Moved { job, .. } = moved {
        answer.moved = true;
        answer.start = Job::kind_in(to).map(|kind| Start { kind, job });
    }
    answer
}
