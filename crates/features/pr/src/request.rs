//! A PR as prw holds it: its key, the row the door kept for it and the state that row names. Its actions are methods:
//! callers ask the PR, they do not read the row and name states.
use prw_core::door::{self, Kept, Machine, Moved};
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};

use crate::engine::{Answer, Ctx, Start, PR};
use crate::event::PrEvent;
use crate::flow;
use crate::jobs::Job;
use crate::picture::Picture;
use crate::pr::Pr;

/// A `PullRequest` is built only from a row whose word names a state (`of`): it always has both.
const HAS_A_ROW: &str = "a PullRequest is built from its row";

pub struct PullRequest {
    machine: Machine<Pr>,
    state: Pr,
}

impl PullRequest {
    /// The key's row, or a refusal when prw keeps nothing for it.
    pub fn load(ctx: &Ctx, key: &str) -> Result<PullRequest, Failure> {
        PullRequest::read(ctx, key)?
            .ok_or_else(|| refused(format!("{key} has no state kept: send its picture first")))
    }

    /// The key's row, if it has one.
    pub fn read(ctx: &Ctx, key: &str) -> Result<Option<PullRequest>, Failure> {
        door::read(ctx.conn, PR, key)?
            .map(|kept| PullRequest::of(key, kept))
            .transpose()
    }

    /// The PR a row read from the table is of.
    fn of(key: &str, kept: Kept) -> Result<PullRequest, Failure> {
        let machine = Machine::of(key, Some(kept));
        match machine.state() {
            Some(state) => Ok(PullRequest { machine, state }),
            None => Err(refused(format!(
                "{key} is in {}, no state of the PR table",
                machine.row().map_or("", |kept| kept.state.as_str())
            ))),
        }
    }

    /// Whether the key is a PR that goes on: it has a row and it is not merged or closed.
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
        self.machine.row().expect(HAS_A_ROW)
    }

    pub fn into_kept(self) -> Kept {
        self.machine.into_row().expect(HAS_A_ROW)
    }

    /// The word the db keeps for its state.
    pub fn id(&self) -> &'static str {
        self.state.id()
    }

    /// Whether `job` runs on it: the state the job runs in, and a job of that kind on the row.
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

    pub fn is_open(&self) -> bool {
        !self.state.has_ended()
    }

    pub fn is_in_review(&self) -> bool {
        self.state == Pr::InReview
    }

    pub fn waits_for_github(&self) -> bool {
        self.state == Pr::WaitsForGitHub
    }

    pub fn is_held(&self) -> bool {
        self.state == Pr::Held
    }

    pub fn is_your_call(&self) -> bool {
        self.state == Pr::YourCall
    }

    /// The latest picture of the PR with the facts prw keeps.
    pub fn picture(&self, ctx: &Ctx) -> Result<Picture, Failure> {
        ctx.picture(self.key())
    }

    /// The state its picture moves it to now, if it acts on it.
    pub fn takes(&self, picture: &Picture) -> Option<Pr> {
        self.state.takes(picture)
    }

    /// Move the PR into `to` as `who`, at the version just read: the event is the table's for that way, else the one
    /// that enters `to`. The state that runs a job gets its id on the row; the answer names the owner to start.
    pub fn enter(&self, ctx: &mut Ctx, to: Pr, who: Who, why: &str) -> Result<Answer, Failure> {
        let event = flow::event(ctx.table()?, self.state.id(), to.id(), who)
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

    /// A PR prw sees for the first time: `first` starts it in `to`, as the check, only while it has no row.
    pub fn first_seen(ctx: &mut Ctx, key: &str, first: PrEvent, to: Pr) -> Result<Answer, Failure> {
        let moved = Machine::<Pr>::of(key, None)
            .advance(first, Who::Check)
            .pinned(Some(0))
            .why(first.as_str())
            .job(Job::kind_in(to))
            .send(ctx.conn, ctx.reg, ctx.now)?;
        Ok(answer_of(key, to, moved))
    }

    /// A teammate's PR moved to Quiet by hand: Held by you, until you bring it back, or it is merged or closed.
    pub fn move_to_quiet(&self, ctx: &mut Ctx) -> Result<Answer, Failure> {
        self.refuse_own(ctx)?;
        if self.is_held() {
            return Ok(Answer::new(self.key(), "held"));
        }
        self.enter(ctx, Pr::Held, Who::You, "moved to Quiet by hand")
    }

    /// A teammate's Held PR released: In review, so the news decide its band at the next check.
    pub fn back_from_quiet(&self, ctx: &mut Ctx) -> Result<Answer, Failure> {
        self.refuse_own(ctx)?;
        if !self.is_held() {
            return Ok(Answer::new(self.key(), self.state.id()));
        }
        self.enter(ctx, Pr::InReview, Who::You, "back from Quiet by hand")
    }

    fn refuse_own(&self, ctx: &Ctx) -> Result<(), Failure> {
        if self.picture(ctx)?.mine {
            return Err(refused("your own PR does not move to Quiet by hand"));
        }
        Ok(())
    }

    /// Review now, or a pass queued: the PR goes In review.
    pub fn start_review(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::InReview, who, why)
    }

    /// Fixing: its fix session starts again.
    pub fn fix_again(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::Fixing, who, why)
    }

    /// Behind main: its next check rebases it.
    pub fn fall_behind(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::BehindMain, who, why)
    }

    /// What follows from the PR entering `to`: a change asked is taken by Reworking; a PR that ended closes its items
    /// and forgets what it had unsent.
    fn entered(&self, ctx: &mut Ctx, to: Pr) -> Result<(), Failure> {
        match to {
            Pr::Reworking => keep::clear_change(ctx.conn, self.key()),
            Pr::Merged | Pr::Closed => {
                crate::items::close(ctx, self.key())?;
                crate::unsent::forget(ctx, self.key())
            }
            Pr::Draft
            | Pr::InReview
            | Pr::Fixing
            | Pr::WaitsForGitHub
            | Pr::Pushing
            | Pr::Staged
            | Pr::YourCall
            | Pr::Held
            | Pr::BehindMain
            | Pr::ConflictsWithMain
            | Pr::CheckFailing
            | Pr::Merging
            | Pr::MergeRefused => Ok(()),
        }
    }
}

/// What the door's answer to a move into `to` says: whether it moved, and the owner to start.
fn answer_of(key: &str, to: Pr, moved: Moved) -> Answer {
    let mut answer = Answer::new(key, to.id());
    if let Moved::Moved { job, .. } = moved {
        answer.moved = true;
        answer.start = Job::kind_in(to).map(|kind| Start { kind, job });
    }
    answer
}
