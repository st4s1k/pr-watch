//! A pass in the `pass` table: its moves through the door, the session that runs it, the head it ended on.
use prw_core::check::Place;
use prw_core::door::{self, Machine, MoveRow, Moved};
use prw_core::pass::{Pass, PassEvent};
use prw_core::state::table_of;
use prw_core::store::Connection;
use prw_core::table::{Registry, TableDef, Who};
use prw_core::wire::{refused, Failure};
use prw_core::{clock, keep};
use prw_pr::engine::{Ctx, PASS_MARK, PASS_SESSION, PASS_SHORT};
use prw_pr::jobs::Job;
use prw_pr::picture::Mark;
use prw_pr::request::PullRequest;

use crate::act::Act;
use crate::claim::Claim;
use crate::closes::Close;
use crate::oldguard::OldGuard;
use crate::plan::PlanLimit;
use crate::reread::Reread;
use crate::runs::{Ended, How, Runs};
use crate::wrongs::Wrongs;

pub use prw_pr::engine::PASS;
const BY_HAND: &str = "pass-asked";
const READ: &str = "pass-head";
const RESUME: &str = "pass-resume";
/// Who did something since the PR's last review, for the pass that is for it (key: the PR).
const NEWS: &str = "pass-news";

/// The verdict's why when the comment review carried the triage note.
pub(crate) const CARRIED: &str = "carried";

/// The pass's end while it posts (state Ending), read from its row and its moves since the session's `end`.
pub(crate) struct Ending {
    /// The row's version: a receipt is sent pinned to it.
    pub(crate) version: i64,
    /// When the pass last moved (every receipt renews it).
    pub(crate) since: i64,
    /// The newest move's event: `end`, a receipt, `take` or `fail`.
    pub(crate) last: String,
    /// The effects that went, each with its why: `lock-off`, `verdict`, `note` and `mark`.
    pub(crate) receipts: Vec<(String, String)>,
    /// Why the last posting failed, until the next one takes it up.
    pub(crate) failed: Option<String>,
}

impl Ending {
    pub(crate) fn has(&self, event: PassEvent) -> bool {
        self.receipts.iter().any(|(word, _)| word == event.as_str())
    }

    /// The verdict was a comment review: it carried the triage, so no note of its own is due.
    pub(crate) fn carried(&self) -> bool {
        self.receipts
            .iter()
            .any(|(word, why)| word == PassEvent::Verdict.as_str() && why == CARRIED)
    }

    /// One effect's receipt, pinned to the version this poster holds: a refusal means another poster took the end over.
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
        Ok(())
    }
}

/// The review pass of one PR, by its key: its moves through the door, the session that runs it and the head it ended on
/// are its methods (`prw_core::pass::Pass` holds its states, as `Pr` does for `PullRequest`).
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

    /// The keys of the passes in `state`.
    pub fn keys_in(ctx: &Ctx, state: &str) -> Result<Vec<String>, Failure> {
        Ok(door::KeyState::list(ctx.conn, ctx.reg, Some(PASS))?
            .into_iter()
            .filter(|kept| kept.state == state)
            .map(|kept| kept.key)
            .collect())
    }

    /// The pass's state id, if the PR has one.
    pub fn state(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        Ok(door::Kept::read(ctx.conn, PASS, self.key)?.map(|kept| kept.state))
    }

    /// One move of the pass through the door: a start names the review job on its row.
    pub fn advance(&self, ctx: &mut Ctx, event: PassEvent, who: Who) -> Result<Moved, Failure> {
        Machine::<Pass>::read(ctx.conn, self.key)?
            .advance(event, who)
            .why(event.as_str())
            .job((event == PassEvent::Start).then_some(Job::Review.kind()))
            .send(ctx.conn, ctx.reg, ctx.now)
    }

    /// A pass for a head again: what was kept of the one before goes, the pass is queued.
    pub fn queue(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.queue_pass(ctx)?;
        self.enter_review(ctx)
    }

    /// A short pass is queued: the PR stays where it is (no lock, no review), and `ended_on` marks no head read.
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

    /// A teammate's PR that waits is In review once a pass of it is queued (your own PR is moved by Review now).
    fn enter_review(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, self.key)?;
        if pr.waits_for_github() && !ctx.picture(self.key)?.mine {
            pr.start_review(ctx, Who::App, "a pass is queued")?;
        }
        Ok(())
    }

    pub fn session(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        self.session_in(ctx.conn)
    }

    /// The session that runs the pass, read from the db alone.
    pub fn session_in(&self, conn: &Connection) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(PASS_SESSION, self.key)
    }

    /// The pass runs in session `id`; `by_hand` when you asked for it.
    pub fn started(&self, ctx: &mut Ctx, id: &str, by_hand: bool) -> Result<(), Failure> {
        let key = self.key;
        keep::Keep::on(ctx.conn).note_put(PASS_SESSION, key, id)?;
        let picture = ctx.picture(key)?;
        let head = picture.head;
        keep::Keep::on(ctx.conn).note_put(READ, key, &head)?;
        let before = keep::Keep::on(ctx.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<Mark>(&mark).ok())
            .unwrap_or_default();
        for one in Wrongs::resolved_unchanged(&before, &head, &picture.resolved) {
            crate::wrongs::Wrong {
                pr: key,
                head: &head,
                finding: &one.text,
                how: "resolved by the author",
            }
            .add(ctx.conn, ctx.now);
        }
        // what comes after this moment is news for the next pass, also what lands while this one runs
        let mark = Mark {
            head: head.clone(),
            at: clock::stamp(ctx.now),
            resolved: picture
                .resolved
                .into_iter()
                .chain(picture.others_resolved)
                .map(|one| one.id)
                .collect(),
            others: true,
        };
        keep::Keep::on(ctx.conn).note_put(
            PASS_MARK,
            key,
            &serde_json::to_string(&mark).unwrap_or_default(),
        )?;
        keep::Keep::on(ctx.conn).note_del(RESUME, key)?;
        PlanLimit::forget(ctx.conn, key)?;
        if by_hand {
            keep::Keep::on(ctx.conn).note_put(BY_HAND, key, "1")?;
        } else {
            keep::Keep::on(ctx.conn).note_del(BY_HAND, key)?;
        }
        Ok(())
    }

    /// The head the pass started on: the one it reads, whatever is pushed meanwhile.
    pub fn head_read(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get(READ, self.key)
    }

    pub fn by_hand(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(BY_HAND, self.key)?
            .is_some())
    }

    /// The pass ended on `head`: it does not start again by itself for that head, and the staged fixes wait for it no more
    /// (it read them, or it was stopped and nothing will).
    pub fn ended_on(&self, ctx: &mut Ctx, head: &str) -> Result<(), Failure> {
        let key = self.key;
        // a short pass read no review's worth of the PR: it ends without a head read
        if keep::Keep::on(ctx.conn)
            .note_get(PASS_SHORT, key)?
            .is_some()
        {
            return keep::Keep::on(ctx.conn).note_del(PASS_SHORT, key);
        }
        keep::Keep::on(ctx.conn).note_del(prw_pr::engine::STAGED_UNREAD, key)?;
        let began = keep::Keep::on(ctx.conn)
            .note_get(prw_pr::engine::PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<prw_pr::picture::Mark>(&mark).ok())
            .map(|mark| mark.at);
        prw_pr::debate::Debate::of(key).pass_ended(ctx.conn, began.as_deref())?;
        keep::Keep::on(ctx.conn).note_put(prw_pr::engine::PASS_ENDED, key, head)?;
        keep::Keep::on(ctx.conn).note_put(
            prw_pr::engine::PASS_ENDED_AT,
            key,
            &clock::stamp(ctx.now),
        )?;
        keep::Keep::on(ctx.conn).note_del(NEWS, key)?;
        keep::Keep::on(ctx.conn).note_del(RESUME, key)
    }

    /// The pass is for what came after `since` (the mark, or your last review): `start-pass` then takes the reviewed
    /// head again, lists those words and says so in the first words.
    pub fn news_put(&self, ctx: &mut Ctx, since: &Mark) -> Result<(), Failure> {
        let kept = serde_json::to_string(since).unwrap_or_default();
        keep::Keep::on(ctx.conn).note_put(NEWS, self.key, &kept)
    }

    /// What the pass counts from, when it is for news; None for any other pass.
    pub fn news(&self, ctx: &Ctx) -> Result<Option<Mark>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(NEWS, self.key)?
            .map(|kept| serde_json::from_str(&kept).unwrap_or_default()))
    }

    pub fn ended_head(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get(prw_pr::engine::PASS_ENDED, self.key)
    }

    /// A paused pass goes on first at the next free worker, once `after` (the PR that took its worker) has started; ""
    /// waits for no one. None: it waits for you.
    pub fn resume_next(&self, ctx: &mut Ctx, after: Option<&str>) -> Result<(), Failure> {
        match after {
            Some(after) => keep::Keep::on(ctx.conn).note_put(RESUME, self.key, after),
            None => keep::Keep::on(ctx.conn).note_del(RESUME, self.key),
        }
    }

    /// The paused pass goes on at the next free worker: it was told so, and what took its worker has started.
    pub fn resumes_next(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let Some(after) = keep::Keep::on(ctx.conn).note_get(RESUME, self.key)? else {
            return Ok(false);
        };
        Ok(after.is_empty() || !ReviewPass::keys_in(ctx, "queued")?.contains(&after))
    }

    /// The paused pass is told to go on at the next free worker (shown on its card).
    pub fn goes_on_next(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(RESUME, self.key)?
            .is_some())
    }
}

/// The pass's end, as the session asked for it and as posting it went.
impl ReviewPass<'_> {
    /// The end while the pass is Ending; none in any other state.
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

    /// One move of the end pinned to the version the poster holds: the new version. A refusal means another poster moved it.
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

    /// The run the pass was: finished with the comments it posted, or stopped when it was ended early.
    pub(crate) fn keep_run(&self, ctx: &mut Ctx, claim: &Claim, no_mark: bool) {
        let findings = Runs::posted(ctx.conn, self.key()).unwrap_or_default();
        let how = if no_mark {
            How::Stopped
        } else {
            How::Finished { findings }
        };
        let _ = Runs::end(
            ctx,
            self.key(),
            &Ended {
                session: &claim.session,
                head: &claim.head,
                private: false,
                how,
            },
        );
    }

    /// A posting for the PR is on its way.
    pub fn end_pending(&self, ctx: &Ctx) -> bool {
        self.ending(ctx)
            .ok()
            .flatten()
            .is_some_and(|ending| ending.failed.is_none())
    }

    /// What the pass end still has to do, in a line: a posting on its way, or one that failed and waits for the
    /// session to end the pass again.
    pub fn end_waiting(&self, ctx: &Ctx) -> Option<String> {
        let ending = self.ending(ctx).ok().flatten()?;
        Some(match ending.failed {
            None => "pass end: posting, not finished".into(),
            Some(line) => format!("pass end: failed, {line}"),
        })
    }

    /// The pass is over: its worker is free and it does not start again for this head.
    pub(crate) fn settle(&self, ctx: &mut Ctx, session: &str, head: &str) -> Result<(), Failure> {
        let state = self.state(ctx)?;
        if matches!(state.as_deref(), Some("running" | "ending")) {
            let by = if state.as_deref() == Some("ending") {
                Who::App
            } else {
                Who::Session(session)
            };
            self.advance(ctx, PassEvent::Done, by)?;
            self.ended_on(ctx, head)?;
            Close::pass_ended(ctx, self.key())?;
            let word = if Runs::posted(ctx.conn, self.key())? > 0 {
                "findings"
            } else {
                "nothing"
            };
            self.review_over(ctx, word)?;
        }
        Ok(())
    }

    /// The PR's In review job ends with the pass: the PR goes where its picture says. A private review of yours ends
    /// its job with `self-end`.
    fn review_over(&self, ctx: &mut Ctx, word: &str) -> Result<(), Failure> {
        let Ok(pr) = PullRequest::load(ctx, self.key()) else {
            return Ok(());
        };
        let kept = pr.kept();
        if pr.is_in_review() && kept.job.starts_with("review-") && !ctx.picture(self.key())?.mine {
            PullRequest::done(ctx, self.key(), word, &kept.job)?;
        }
        Ok(())
    }
}

pub fn register(registry: &mut Registry) {
    registry.add(table());
    registry.add_step(Place::Cards, OldGuard::sweep);
    registry.add_step(Place::Cards, Reread::run);
    registry.add_step(Place::Reviews, Act::run);
}

fn table() -> TableDef {
    table_of::<Pass>()
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
