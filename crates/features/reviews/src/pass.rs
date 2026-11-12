//! A pass in the `pass` table: its moves through the door, the session that runs it, the head it ended on.
use prw_core::door::{self, Machine, Moved};
use prw_core::pass::{Pass, PassEvent};
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{clock, keep};
use prw_pr::engine::{Ctx, PASS_MARK};
use prw_pr::jobs::Job;
use prw_pr::picture::Mark;
use prw_pr::request::PullRequest;

pub use prw_pr::engine::PASS;
const SESSION: &str = "pass-session";
const BY_HAND: &str = "pass-asked";
const READ: &str = "pass-head";
const RESUME: &str = "pass-resume";
/// Who did something since the PR's last review, for the pass that is for it (key: the PR).
const NEWS: &str = "pass-news";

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
        keep::note_put(ctx.conn, crate::short::NOTE, self.key, short)
    }

    fn queue_pass(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        door::forget(ctx.conn, PASS, self.key)?;
        for kind in [SESSION, BY_HAND, RESUME, NEWS, crate::short::NOTE] {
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
        keep::note_get(conn, SESSION, self.key)
    }

    /// The pass runs in session `id`; `by_hand` when you asked for it.
    pub fn started(&self, ctx: &mut Ctx, id: &str, by_hand: bool) -> Result<(), Failure> {
        let key = self.key;
        keep::note_put(ctx.conn, SESSION, key, id)?;
        let picture = ctx.picture(key)?;
        let head = picture.head;
        keep::note_put(ctx.conn, READ, key, &head)?;
        let before = keep::note_get(ctx.conn, PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<Mark>(&mark).ok())
            .unwrap_or_default();
        for one in crate::wrongs::resolved_unchanged(&before, &head, &picture.resolved) {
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
        crate::plan::forget(ctx.conn, key)?;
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
        if keep::note_get(ctx.conn, crate::short::NOTE, key)?.is_some() {
            return keep::note_del(ctx.conn, crate::short::NOTE, key);
        }
        keep::note_del(ctx.conn, prw_pr::engine::STAGED_UNREAD, key)?;
        let began = keep::note_get(ctx.conn, prw_pr::engine::PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<prw_pr::picture::Mark>(&mark).ok())
            .map(|mark| mark.at);
        prw_pr::debate::pass_ended(ctx.conn, key, began.as_deref())?;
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
