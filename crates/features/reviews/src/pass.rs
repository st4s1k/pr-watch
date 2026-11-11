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

/// The pass's state id, if the PR has one.
pub fn state(ctx: &Ctx, key: &str) -> Result<Option<String>, Failure> {
    Ok(door::read(ctx.conn, PASS, key)?.map(|kept| kept.state))
}

/// One move of the pass through the door: a start names the review job on its row.
pub fn advance(ctx: &mut Ctx, key: &str, event: PassEvent, who: Who) -> Result<Moved, Failure> {
    Machine::<Pass>::read(ctx.conn, key)?
        .advance(event, who)
        .why(event.as_str())
        .job((event == PassEvent::Start).then_some(Job::Review.kind()))
        .send(ctx.conn, ctx.reg, ctx.now)
}

/// A pass for a head again: what was kept of the one before goes, the pass is queued.
pub fn queue(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
    queue_pass(ctx, key)?;
    enter_review(ctx, key)
}

/// A short pass is queued: the PR stays where it is (no lock, no review), and `ended_on` marks no head read.
pub fn queue_short(ctx: &mut Ctx, key: &str, short: &str) -> Result<(), Failure> {
    queue_pass(ctx, key)?;
    keep::note_put(ctx.conn, crate::short::NOTE, key, short)
}

fn queue_pass(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
    door::forget(ctx.conn, PASS, key)?;
    for kind in [SESSION, BY_HAND, RESUME, NEWS, crate::short::NOTE] {
        keep::note_del(ctx.conn, kind, key)?;
    }
    advance(ctx, key, PassEvent::Queue, Who::App).map(|_| ())
}

/// A teammate's PR that waits is In review once a pass of it is queued (your own PR is moved by Review now).
fn enter_review(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
    let pr = PullRequest::load(ctx, key)?;
    if pr.waits_for_github() && !ctx.picture(key)?.mine {
        pr.start_review(ctx, Who::App, "a pass is queued")?;
    }
    Ok(())
}

pub fn session(ctx: &Ctx, key: &str) -> Result<Option<String>, Failure> {
    session_in(ctx.conn, key)
}

/// The session that runs the pass, read from the db alone.
pub fn session_in(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
    keep::note_get(conn, SESSION, key)
}

/// The pass runs in session `id`; `by_hand` when you asked for it.
pub fn started(ctx: &mut Ctx, key: &str, id: &str, by_hand: bool) -> Result<(), Failure> {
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
pub fn head_read(ctx: &Ctx, key: &str) -> Result<Option<String>, Failure> {
    keep::note_get(ctx.conn, READ, key)
}

pub fn by_hand(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
    Ok(keep::note_get(ctx.conn, BY_HAND, key)?.is_some())
}

/// The pass ended on `head`: it does not start again by itself for that head, and the staged fixes wait for it no more
/// (it read them, or it was stopped and nothing will).
pub fn ended_on(ctx: &mut Ctx, key: &str, head: &str) -> Result<(), Failure> {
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
pub fn news_put(ctx: &mut Ctx, key: &str, who: &[String]) -> Result<(), Failure> {
    keep::note_put(ctx.conn, NEWS, key, &who.join(", "))
}

/// Who did something since the PR's last review, when the pass is for that; empty for any other pass.
pub fn news(ctx: &Ctx, key: &str) -> Result<Vec<String>, Failure> {
    Ok(keep::note_get(ctx.conn, NEWS, key)?
        .map(|who| who.split(", ").map(String::from).collect())
        .unwrap_or_default())
}

pub fn ended_head(ctx: &Ctx, key: &str) -> Result<Option<String>, Failure> {
    keep::note_get(ctx.conn, prw_pr::engine::PASS_ENDED, key)
}

/// A paused pass goes on first at the next free worker, once `after` (the PR that took its worker) has started; ""
/// waits for no one. None: it waits for you.
pub fn resume_next(ctx: &mut Ctx, key: &str, after: Option<&str>) -> Result<(), Failure> {
    match after {
        Some(after) => keep::note_put(ctx.conn, RESUME, key, after),
        None => keep::note_del(ctx.conn, RESUME, key),
    }
}

/// The paused pass goes on at the next free worker: it was told so, and what took its worker has started.
pub fn resumes_next(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
    let Some(after) = keep::note_get(ctx.conn, RESUME, key)? else {
        return Ok(false);
    };
    Ok(after.is_empty() || !keys_in(ctx, "queued")?.contains(&after))
}

/// The paused pass is told to go on at the next free worker (shown on its card).
pub fn goes_on_next(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
    Ok(keep::note_get(ctx.conn, RESUME, key)?.is_some())
}

/// The keys of the passes in `state`.
pub fn keys_in(ctx: &Ctx, state: &str) -> Result<Vec<String>, Failure> {
    Ok(door::list(ctx.conn, ctx.reg, Some(PASS))?
        .into_iter()
        .filter(|kept| kept.state == state)
        .map(|kept| kept.key)
        .collect())
}
