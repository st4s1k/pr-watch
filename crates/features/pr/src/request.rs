//! A PR as prw holds it: its key, the row the door kept for it and the state that row names. Its actions are methods:
//! callers ask the PR, they do not read the row and name states.
use prw_core::door::{self, Kept, Machine, Moved};
use prw_core::keep::{self, Done};
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};

use crate::engine::{Answer, Ctx, Start, PR, PUSH_NOTE, PUSH_NOTE_DUE, REPLY_UNSURE};
use crate::event::PrEvent;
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
        door::Kept::read(ctx.conn, PR, key)?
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

    /// The PR is in Merge refused.
    pub fn is_merge_refused(&self) -> bool {
        self.state == Pr::MergeRefused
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
    pub fn moved_by(&self, picture: &Picture) -> Option<Pr> {
        self.state.moved_by(picture)
    }

    /// Move the PR into `to` as `who`, at the version just read: the event is the table's for that way, else the one
    /// that enters `to`. The state that runs a job gets its id on the row; the answer names the owner to start.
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

    /// A teammate's PR moved to Quiet by hand: Quiet by you, until you bring it back, or it is merged or closed.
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

    /// Check failing: its check session is taken up again.
    pub fn check_again(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::CheckFailing, who, why)
    }

    /// Merge refused: its merge is tried again at the next check.
    pub fn merge_again(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::Merging, who, why)
    }

    /// Behind main: its next check rebases it.
    pub fn fall_behind(&self, ctx: &mut Ctx, who: Who, why: &str) -> Result<Answer, Failure> {
        self.enter(ctx, Pr::BehindMain, who, why)
    }

    /// Pushing: staged fixes pushed now by you. Already pushing returns the running push job.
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

    /// Draft marked ready on GitHub by you: it goes where the check's read of a ready draft sends it.
    pub fn mark_ready(&self, ctx: &mut Ctx, why: &str) -> Result<Answer, Failure> {
        if self.state != Pr::Draft {
            return Ok(Answer::new(self.key(), self.id()));
        }
        let to = crate::pictures::left_draft(&self.picture(ctx)?);
        self.enter(ctx, to, Who::You, why)
    }

    /// What follows from the PR entering `to`: a change asked is taken by Reworking; a PR that ended closes its items
    /// and forgets what it had unsent.
    fn entered(&self, ctx: &mut Ctx, to: Pr) -> Result<(), Failure> {
        match to {
            Pr::Reworking => keep::Keep::on(ctx.conn).clear_change(self.key()),
            Pr::Merged | Pr::Closed => {
                crate::items::PrItem::close_all(ctx, self.key())?;
                PullRequest::forget_unsent(ctx, self.key())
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

    /// `prw state change <key>`: a change you asked for in a chat is a fact of the PR, kept until its owner's done, then
    /// Reworking, owned by the ticket's build session. The merge holds while it is open.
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

    /// `prw state done <key> <outcome> --job <id>`: an owner ends its job. The table picks the next state, by the
    /// priority, and the answer names its owner to start. A done from a job that does not own the state is kept and
    /// taken once the row allows.
    pub fn done(ctx: &mut Ctx, key: &str, word: &str, job: &str) -> Result<Answer, Failure> {
        PullRequest::done_because(ctx, key, word, job, None)
    }

    /// `done` that gives the move's reason (the card shows it) instead of "<job> done: <word>".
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

    /// The key just entered a state with a job: a done that waited for that job is taken now (and the next one after
    /// it).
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

    /// What a PR leaves unsent when it ends (Merged or Closed): replies not posted, staged fixes, the push note and
    /// the notes of a reply that got no answer. Nothing can still be posted to it, so nothing is kept.
    fn forget_unsent(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Replies::on(ctx.conn).drop_unposted(key)?;
        keep::Keep::on(ctx.conn).clear_staged(key)?;
        keep::Keep::on(ctx.conn).note_del(PUSH_NOTE, key)?;
        keep::Keep::on(ctx.conn).note_del(PUSH_NOTE_DUE, key)?;
        keep::Keep::on(ctx.conn).note_del_under(REPLY_UNSURE, &format!("{key}/"))
    }

    /// The same for the PRs that ended before the move did it.
    pub fn sweep_unsent(ctx: &mut Ctx) -> Result<(), Failure> {
        let table = ctx.reg.table(PR).ok_or_else(|| usage("no table pr"))?;
        let mut keys = keep::Keep::on(ctx.conn).keys_with_unsent()?;
        keys.extend(
            keep::Keep::on(ctx.conn)
                .notes(PUSH_NOTE)?
                .into_iter()
                .map(|(key, _)| key),
        );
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

    /// The PR keys with a state that has not ended.
    pub fn open_keys(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        let table = ctx.table()?;
        Ok(door::KeyState::list(ctx.conn, ctx.reg, Some(PR))?
            .into_iter()
            .filter(|kept| table.state(&kept.state).is_some_and(|state| !state.end))
            .map(|kept| kept.key)
            .collect())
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
