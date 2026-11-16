//! A pass in the `pass` table: its moves through the door, the session that runs it, the head it ended on.
use prw_core::check::Place;
use prw_core::door::{self, Machine, Moved};
use prw_core::pass::{Pass, PassEvent};
use prw_core::state::table_of;
use prw_core::store::Connection;
use prw_core::table::{Registry, TableDef, Who};
use prw_core::wire::{usage, Failure};
use prw_core::{clock, keep};
use prw_pr::engine::{Ctx, PASS_MARK, PASS_SESSION, PASS_SHORT, REVIEW_END};
use prw_pr::jobs::Job;
use prw_pr::picture::Mark;
use prw_pr::request::PullRequest;
use serde::{Deserialize, Serialize};

use crate::act::Act;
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

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct End {
    pub(crate) session: String,
    pub(crate) head: String,
    pub(crate) verdict: String,
    pub(crate) note: Option<String>,
    pub(crate) no_mark: bool,
    pub(crate) author: String,
    pub(crate) at: i64,
    /// pending, ok or failed
    pub(crate) state: String,
    pub(crate) line: String,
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
        Ok(door::list(ctx.conn, ctx.reg, Some(PASS))?
            .into_iter()
            .filter(|kept| kept.state == state)
            .map(|kept| kept.key)
            .collect())
    }

    /// The pass's state id, if the PR has one.
    pub fn state(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        Ok(door::read(ctx.conn, PASS, self.key)?.map(|kept| kept.state))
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
        keep::note_put(ctx.conn, PASS_SHORT, self.key, short)
    }

    fn queue_pass(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        door::forget(ctx.conn, PASS, self.key)?;
        for kind in [PASS_SESSION, BY_HAND, RESUME, NEWS, PASS_SHORT] {
            keep::note_del(ctx.conn, kind, self.key)?;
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
        keep::note_get(conn, PASS_SESSION, self.key)
    }

    /// The pass runs in session `id`; `by_hand` when you asked for it.
    pub fn started(&self, ctx: &mut Ctx, id: &str, by_hand: bool) -> Result<(), Failure> {
        let key = self.key;
        keep::note_put(ctx.conn, PASS_SESSION, key, id)?;
        let picture = ctx.picture(key)?;
        let head = picture.head;
        keep::note_put(ctx.conn, READ, key, &head)?;
        let before = keep::note_get(ctx.conn, PASS_MARK, key)?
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
            resolved: picture.resolved.into_iter().map(|one| one.id).collect(),
        };
        keep::note_put(
            ctx.conn,
            PASS_MARK,
            key,
            &serde_json::to_string(&mark).unwrap_or_default(),
        )?;
        keep::note_del(ctx.conn, RESUME, key)?;
        PlanLimit::forget(ctx.conn, key)?;
        if by_hand {
            keep::note_put(ctx.conn, BY_HAND, key, "1")?;
        } else {
            keep::note_del(ctx.conn, BY_HAND, key)?;
        }
        Ok(())
    }

    /// The head the pass started on: the one it reads, whatever is pushed meanwhile.
    pub fn head_read(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::note_get(ctx.conn, READ, self.key)
    }

    pub fn by_hand(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(keep::note_get(ctx.conn, BY_HAND, self.key)?.is_some())
    }

    /// The pass ended on `head`: it does not start again by itself for that head, and the staged fixes wait for it no more
    /// (it read them, or it was stopped and nothing will).
    pub fn ended_on(&self, ctx: &mut Ctx, head: &str) -> Result<(), Failure> {
        let key = self.key;
        // a short pass read no review's worth of the PR: it ends without a head read
        if keep::note_get(ctx.conn, PASS_SHORT, key)?.is_some() {
            return keep::note_del(ctx.conn, PASS_SHORT, key);
        }
        keep::note_del(ctx.conn, prw_pr::engine::STAGED_UNREAD, key)?;
        let began = keep::note_get(ctx.conn, prw_pr::engine::PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<prw_pr::picture::Mark>(&mark).ok())
            .map(|mark| mark.at);
        prw_pr::debate::Debate::of(key).pass_ended(ctx.conn, began.as_deref())?;
        keep::note_put(ctx.conn, prw_pr::engine::PASS_ENDED, key, head)?;
        keep::note_put(
            ctx.conn,
            prw_pr::engine::PASS_ENDED_AT,
            key,
            &clock::stamp(ctx.now),
        )?;
        keep::note_del(ctx.conn, NEWS, key)?;
        keep::note_del(ctx.conn, RESUME, key)
    }

    /// The pass is for what came since the PR's last review: these people did it (`start-pass` then takes the reviewed head
    /// again, and the first words say so).
    pub fn news_put(&self, ctx: &mut Ctx, who: &[String]) -> Result<(), Failure> {
        keep::note_put(ctx.conn, NEWS, self.key, &who.join(", "))
    }

    /// Who did something since the PR's last review, when the pass is for that; empty for any other pass.
    pub fn news(&self, ctx: &Ctx) -> Result<Vec<String>, Failure> {
        Ok(keep::note_get(ctx.conn, NEWS, self.key)?
            .map(|who| who.split(", ").map(String::from).collect())
            .unwrap_or_default())
    }

    pub fn ended_head(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::note_get(ctx.conn, prw_pr::engine::PASS_ENDED, self.key)
    }

    /// A paused pass goes on first at the next free worker, once `after` (the PR that took its worker) has started; ""
    /// waits for no one. None: it waits for you.
    pub fn resume_next(&self, ctx: &mut Ctx, after: Option<&str>) -> Result<(), Failure> {
        match after {
            Some(after) => keep::note_put(ctx.conn, RESUME, self.key, after),
            None => keep::note_del(ctx.conn, RESUME, self.key),
        }
    }

    /// The paused pass goes on at the next free worker: it was told so, and what took its worker has started.
    pub fn resumes_next(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let Some(after) = keep::note_get(ctx.conn, RESUME, self.key)? else {
            return Ok(false);
        };
        Ok(after.is_empty() || !ReviewPass::keys_in(ctx, "queued")?.contains(&after))
    }

    /// The paused pass is told to go on at the next free worker (shown on its card).
    pub fn goes_on_next(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(keep::note_get(ctx.conn, RESUME, self.key)?.is_some())
    }
}

/// The pass's end, as the session asked for it and as posting it went.
impl ReviewPass<'_> {
    pub(crate) fn end(&self, ctx: &Ctx) -> Result<Option<End>, Failure> {
        let key = self.key();
        keep::note_get(ctx.conn, REVIEW_END, key)?
            .map(|text| {
                serde_json::from_str(&text)
                    .map_err(|why| usage(format!("{REVIEW_END} of {key}: {why}")))
            })
            .transpose()
    }

    pub(crate) fn put_end(&self, ctx: &mut Ctx, end: &End) -> Result<(), Failure> {
        let text =
            serde_json::to_string(end).map_err(|why| usage(format!("{REVIEW_END}: {why}")))?;
        keep::note_put(ctx.conn, REVIEW_END, self.key(), &text)
    }

    /// The run the pass was: finished with the comments it posted, or stopped when it was ended early.
    pub(crate) fn keep_run(&self, ctx: &mut Ctx, end: &End) {
        let findings = Runs::posted(ctx.conn, self.key()).unwrap_or_default();
        let how = if end.no_mark {
            How::Stopped
        } else {
            How::Finished { findings }
        };
        let _ = Runs::end(
            ctx,
            self.key(),
            &Ended {
                session: &end.session,
                head: &end.head,
                private: false,
                how,
            },
        );
    }

    /// A posting for the PR is on its way.
    pub fn end_pending(&self, ctx: &Ctx) -> bool {
        self.end(ctx)
            .ok()
            .flatten()
            .is_some_and(|end| end.state == "pending")
    }

    /// What the pass end still has to do, in a line: a posting on its way, or one that failed and waits for the
    /// session to end the pass again.
    pub fn end_waiting(&self, ctx: &Ctx) -> Option<String> {
        let end = self.end(ctx).ok().flatten()?;
        match end.state.as_str() {
            "pending" => Some("pass end: posting, not finished".into()),
            "failed" => Some(format!("pass end: failed, {}", end.line)),
            _ => None,
        }
    }

    /// The pass is over: its worker is free and it does not start again for this head.
    pub(crate) fn settle(&self, ctx: &mut Ctx, session: &str, head: &str) -> Result<(), Failure> {
        if self.state(ctx)?.as_deref() == Some("running") {
            self.advance(ctx, PassEvent::Done, Who::Session(session))?;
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
