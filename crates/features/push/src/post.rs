//! The replies due of a PR, each posted once in its thread as a comment: never a review, never a verdict.
use std::time::Duration;

use prw_core::clock;
use prw_core::footer;
use prw_core::gh::{Failed, Gh};
use prw_core::keep::{self, Reply};
use prw_core::log;
use prw_core::settings::Repo;
use prw_pr::engine::{Ctx, REPLY_POSTED_AT, REPLY_UNSURE};
use prw_pr::named;
use prw_pr::picture::Thread;

use crate::reread::{self, Refusal};

const LIMIT: Duration = Duration::from_secs(60);
const ISSUE: &str = "repos/{repo}/issues/{number}/comments";
const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(ToString::to_string).collect()
}

/// The args of one comment in the PR's conversation.
fn comment_args(repo: &Repo, number: &str, body: &str) -> Vec<String> {
    let path = ISSUE
        .replace("{repo}", &repo.repo)
        .replace("{number}", number);
    args(&["api", "-X", "POST", &path, "-f", &format!("body={body}")])
}

/// One comment in the PR's conversation. Err: why GitHub did not take it.
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn comment(repo: &Repo, number: &str, body: &str) -> Result<(), String> {
    Gh::find()?
        .call(&repo.host, &comment_args(repo, number, body), LIMIT)
        .map(drop)
        .map_err(|why| format!("{why:?}"))
}

/// The args of the post: in the PR's conversation a comment naming the one it answers; else a reply in the thread.
fn post_args(repo: &Repo, number: &str, reply: &Reply, thread: Option<&Thread>) -> Vec<String> {
    let body = footer::add(&reply.body, footer::SHORT);
    match thread.filter(|thread| !thread.kind.is_empty()) {
        Some(say) => comment_args(repo, number, &named::reply_to(say, &body)),
        None => args(&[
            "api",
            "graphql",
            "-f",
            &format!("query={REPLY}"),
            "-f",
            &format!("thread={}", reply.thread),
            "-f",
            &format!("body={body}"),
        ]),
    }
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

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn send(ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Result<Sent, String> {
    let gh = Gh::find()?;
    let thread = ctx
        .picture(key)
        .map_err(|why| why.line)?
        .threads
        .into_iter()
        .find(|open| open.id == reply.thread);
    match reread::refusal(&gh, repo, key, reply, thread.as_ref())? {
        Some(Refusal::Drop(why)) => return Ok(Sent::Dropped(why)),
        Some(Refusal::Hold(why)) => return Ok(Sent::Held(why)),
        None => {}
    }
    let number = key.rsplit_once('#').map_or("0", |(_, number)| number);
    let at = format!("{key}/{}", reply.thread);
    if let Err(why) = gh.call(
        &repo.host,
        &post_args(repo, number, reply, thread.as_ref()),
        LIMIT,
    ) {
        if matches!(why, Failed::TimedOut) {
            keep::note_put(ctx.conn, REPLY_UNSURE, &at, "1").map_err(|why| why.line)?;
        }
        return Ok(Sent::Failed(format!("{why:?}")));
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
