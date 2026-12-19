use prw_core::log;
use prw_core::state::State;
use prw_core::table::{Owner, Who};
use prw_store::checkouts;
use prw_store::door::{self, Kept, Machine, Moved};
use prw_store::keep::{self, Done};
use prw_store::prjob::{Enqueued, PrWork};
use prw_types::failure::{refused, stale, usage, Failure};
use prw_types::loads::{Load, Loads};

use crate::engine::{
    Answer, Ctx, PushNote, StagedMessage, Start, HELD_ASKED, PR, PUSH_NOTE, STAGED_MESSAGE,
    STOPPED_FROM,
};
use crate::event::PrEvent;
use crate::fact::Fact;
use crate::items::ItemRow;
use crate::jobs::Job;
use crate::picture::Picture;
use crate::pr::{def, Pr, STOPPABLE};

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

    pub fn left(&self, ctx: &Ctx) -> Result<Option<Pr>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(STOPPED_FROM, self.key())?
            .and_then(|id| Pr::parse(&id)))
    }

    pub fn forget_stopped(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(STOPPED_FROM, key)
    }

    pub fn stop(&self, ctx: &mut Ctx) -> Result<Pr, Failure> {
        if !STOPPABLE.contains(&self.state) {
            return Err(refused(format!(
                "only Fixing, Conflicts with main, Check failing and Reworking stop; it is {}",
                def(self.state).word
            )));
        }
        keep::Keep::on(ctx.conn).note_put(STOPPED_FROM, self.key(), self.state.id())?;
        self.enter(ctx, Pr::Stopped, Who::You, "stopped by you")?;
        Ok(Pr::Stopped)
    }

    pub fn resume(&self, ctx: &mut Ctx) -> Result<Pr, Failure> {
        if !self.is_stopped() {
            return Err(refused(format!(
                "{} is {}: not stopped",
                self.key(),
                def(self.state).word
            )));
        }
        let left = self
            .left(ctx)?
            .ok_or_else(|| refused(format!("{} has no state to resume to", self.key())))?;
        self.enter(ctx, left, Who::You, "resumed by you")?;
        Ok(left)
    }

    pub fn owner_gone(&self, ctx: &Ctx, ticket: &str) -> Result<bool, Failure> {
        let keep = keep::Keep::on(ctx.conn);
        let key = self.key();
        match def(self.state).owner {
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
        let why = &self.kept().why;
        if !self.is_your_call() || Job::of_call(why).is_some() || why.contains(checkouts::UNSAVED) {
            return Ok(());
        }
        let mut picture = self.picture(ctx)?;
        picture.findings =
            u32::try_from(ItemRow::open_findings(ctx, self.key())?.len()).unwrap_or(u32::MAX);
        let fact = Fact::first(&picture);
        let nothing_open = matches!(
            fact,
            Fact::Unreviewed
                | Fact::ChecksRunning
                | Fact::ReadyToMerge
                | Fact::ReadyToMergeHeld
                | Fact::WaitsForApproval
        );
        if nothing_open && picture.called_for.is_none() {
            self.enter(
                ctx,
                fact.state(),
                Who::App,
                "the handed change was marked done",
            )?;
        }
        Ok(())
    }

    pub fn moved_by(&self, picture: &Picture) -> Option<Pr> {
        self.state.moved_by(picture)
    }

    pub fn enter(&self, ctx: &mut Ctx, to: Pr, who: Who, why: &str) -> Result<Answer, Failure> {
        let event = PrEvent::between(ctx.table()?, self.state.id(), to.id(), who)
            .unwrap_or_else(|| PrEvent::entering(to));
        let moved = self
            .machine
            .advance(event, who)
            .pinned(Some(self.machine.version()))
            .why(why)
            .job(Job::kind_in(to))
            .send(ctx.conn, ctx.reg, ctx.now)?;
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
        self.refuse_own(ctx)?;
        if self.is_held() {
            return Ok(Answer::new(self.key(), "held"));
        }
        let pic = self.picture(ctx)?;
        let asked = pic.flags.review_requested || pic.team_ask.team_requested;
        keep::Keep::on(ctx.conn).note_put(HELD_ASKED, self.key(), if asked { "1" } else { "0" })?;
        self.enter(ctx, Pr::Held, Who::You, "moved to Not reviewed by hand")
    }

    pub fn release_held(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        if !self.is_held() {
            return Ok(Answer::new(self.key(), self.state.id()));
        }
        keep::Keep::on(ctx.conn).note_del(HELD_ASKED, self.key())?;
        self.enter(ctx, Pr::InReview, who, why)
    }

    fn refuse_own(&self, ctx: &Ctx) -> Result<(), Failure> {
        if self.picture(ctx)?.mine {
            return Err(refused("your own PR does not move to Not reviewed by hand"));
        }
        Ok(())
    }

    pub fn start_review(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::InReview, who, why)
    }

    pub fn fix_again(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::Fixing, who, why)
    }

    pub fn check_again(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::CheckFailing, who, why)
    }

    pub fn merge_again(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::Merging, who, why)
    }

    pub fn fall_behind(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::BehindMain, who, why)
    }

    pub fn push_now(&self, ctx: &mut Ctx, why: &str) -> Result<Answer, Failure> {
        if self.is_pushing() {
            let mut answer = Answer::new(self.key(), self.id());
            answer.start = Job::kind_in(Pr::Pushing).map(|kind| Start {
                kind,
                job: self.kept().job.clone(),
            });
            return Ok(answer);
        }
        self.enter(ctx, Pr::Pushing, Who::You, why)
    }

    pub fn mark_ready(&self, ctx: &mut Ctx, why: &str) -> Result<Answer, Failure> {
        if self.state != Pr::Draft {
            return Ok(Answer::new(self.key(), self.id()));
        }
        let to = crate::pictures::left_draft(&self.picture(ctx)?);
        self.enter(ctx, to, Who::You, why)
    }

    fn entered(&self, ctx: &mut Ctx, to: Pr) -> Result<(), Failure> {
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
            | Pr::Merging
            | Pr::MergeRefused => Ok(()),
        }
    }

    pub fn ask_change(ctx: &mut Ctx, key: &str, why: &str) -> Result<Answer, Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if !pr.is_open() {
            return Err(refused(format!(
                "{key} is {}: nothing to change",
                ctx.word(&pr.kept().state)
            )));
        }
        keep::Keep::on(ctx.conn).put_change(key, why, ctx.now)?;
        let picture = pr.picture(ctx)?;
        let mut answer = Answer::new(key, pr.id());
        match pr.moved_by(&picture) {
            Some(to) => answer = pr.enter(ctx, to, Who::App, "a change was asked")?,
            None if Job::of(pr.state()).is_some() => {
                answer.why = "waits for the owner's done".into();
            }
            None => {}
        }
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
        let outcome = Job::of_id(job)
            .and_then(|kind| kind.outcome(word))
            .ok_or_else(|| {
                let kind = job.split('-').next().unwrap_or(job);
                usage(format!("{job} is a {kind} job and has no outcome {word}"))
            })?;
        let mut answer = Answer::new(key, pr.id());
        match keep::Keep::on(ctx.conn).done_state(key, job)? {
            Done::Taken => {
                answer.why = format!("{job} was done already");
                return Ok(answer);
            }
            Done::New | Done::Waiting => {}
        }
        if kept.job != job {
            keep::Keep::on(ctx.conn).put_done(key, job, word, false, ctx.now)?;
            answer.kept = true;
            answer.why = format!(
                "{word} of {job} waits for its turn: {key} is {}{}",
                ctx.word(&kept.state),
                if kept.job.is_empty() {
                    String::new()
                } else {
                    format!(" (job {})", kept.job)
                }
            );
            return Ok(answer);
        }
        let picture = ctx.picture(key)?;
        let to = state.next(outcome, &picture).ok_or_else(|| {
            refused(format!(
                "{word} does not end what {} runs",
                ctx.word(&kept.state)
            ))
        })?;
        let who = if matches!(to, Pr::Merged | Pr::Closed) && !matches!(state, Pr::Merging) {
            Who::Check
        } else {
            Who::App
        };
        let why = because.map_or_else(|| format!("{job} done: {word}"), str::to_string);
        answer = pr.enter(ctx, to, who, &why)?;
        keep::Keep::on(ctx.conn).put_done(key, job, word, true, ctx.now)?;
        PullRequest::take_waiting(ctx, key, &mut answer)?;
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
