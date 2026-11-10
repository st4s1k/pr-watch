//! The replies due of a PR, each posted once in its thread as a comment: never a review, never a verdict.
use prw_core::clock;
use prw_core::footer;
use prw_core::github::{Github, Wrote};
use prw_core::keep::{self, Reply};
use prw_core::log;
use prw_core::settings::Repo;
use prw_pr::engine::{Ctx, REPLY_POSTED_AT, REPLY_UNSURE};
use prw_pr::named;

use crate::reread::{self, Refusal};

/// One comment in the PR's conversation, unless the PR ended. `again`: an earlier try may have landed, so the same words
/// there are enough. Err: why GitHub did not take it.
pub fn comment(repo: &Repo, number: u64, body: &str, again: bool) -> Result<(), String> {
    let github = Github::find()?;
    let pr = github.pr(repo, number);
    let wrote = if again {
        pr.comment_once(body)
    } else {
        pr.comment_open(body)
    };
    wrote.landed().map(drop)
}

/// What became of one reply.
pub enum Sent {
    Posted,
    /// Not wanted any more: its thread is gone or resolved, or a reply of yours is there.
    Dropped(String),
    /// A newer teammate comment: it waits for a new word from its session.
    Held(String),
    /// GitHub or the network did not take it; it stays.
    Failed(String),
}

/// Post one reply and keep that it is posted: first the thread is read again, and nothing goes when a reply of yours
/// is there or a newer comment is.
pub fn one(ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Sent {
    send(ctx, repo, key, reply).unwrap_or_else(Sent::Failed)
}

fn send(ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Result<Sent, String> {
    let github = Github::find()?;
    let thread = ctx
        .picture(key)
        .map_err(|why| why.line)?
        .threads
        .into_iter()
        .find(|open| open.id == reply.thread);
    match reread::refusal(&github, repo, key, reply, thread.as_ref())? {
        Some(Refusal::Drop(why)) => return Ok(Sent::Dropped(why)),
        Some(Refusal::Hold(why)) => return Ok(Sent::Held(why)),
        None => {}
    }
    let number = key
        .rsplit_once('#')
        .and_then(|(_, number)| number.parse().ok())
        .unwrap_or(0);
    let at = format!("{key}/{}", reply.thread);
    let pr = github.pr(repo, number);
    let wrote = match thread.as_ref().filter(|thread| !thread.kind.is_empty()) {
        Some(say) => pr.comment(&named::reply_to(
            say,
            &footer::add(&reply.body, footer::SHORT),
        )),
        None => pr.reply(&reply.thread, &reply.body),
    };
    match wrote {
        Wrote::Done(_) | Wrote::Already => {}
        Wrote::Unsure(why) => {
            keep::note_put(ctx.conn, REPLY_UNSURE, &at, "1").map_err(|why| why.line)?;
            return Ok(Sent::Failed(why.to_string()));
        }
        Wrote::Unreached(why) | Wrote::Refused(why) => return Ok(Sent::Failed(why.to_string())),
    }
    keep::note_del(ctx.conn, REPLY_UNSURE, &at).map_err(|why| why.line)?;
    keep::note_put(ctx.conn, REPLY_POSTED_AT, &at, &clock::stamp(ctx.now))
        .map_err(|why| why.line)?;
    keep::posted_reply(ctx.conn, reply.id).map_err(|why| why.line)?;
    Ok(Sent::Posted)
}

/// Post what is due, how many went up. A reply that is not wanted any more is dropped and one behind a newer comment
/// waits; the ones after them go on. A failure stops the loop: the next reply would fail the same way.
pub fn due(ctx: &mut Ctx, repo: &Repo, key: &str) -> usize {
    let Ok(replies) = keep::due_replies(ctx.conn, key) else {
        return 0;
    };
    let mut posted = 0;
    for reply in replies {
        let thread = &reply.thread;
        match one(ctx, repo, key, &reply) {
            Sent::Posted => {
                posted += 1;
                log::action(&format!("{key}: replied in {thread}"));
            }
            Sent::Dropped(why) => {
                let _ = keep::drop_draft(ctx.conn, key, thread);
                let _ = keep::note_del(ctx.conn, REPLY_UNSURE, &format!("{key}/{thread}"));
                log::action(&format!("{key}: reply in {thread} dropped: {why}"));
            }
            Sent::Held(why) => log::action(&format!("{key}: a reply waits: {why}")),
            Sent::Failed(why) => {
                log::action(&format!("{key}: a reply waits: {why}"));
                break;
            }
        }
    }
    posted
}
