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

use crate::reread;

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

/// Post one reply and keep that it is posted: first the thread is read again, and nothing goes when a reply of yours
/// is there or a newer comment is. Err: why GitHub did not take it; the reply stays.
pub fn one(ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Result<(), String> {
    let gh = Gh::find()?;
    let thread = ctx
        .picture(key)
        .map_err(|why| why.line)?
        .threads
        .into_iter()
        .find(|open| open.id == reply.thread);
    if let Some(why) = reread::refusal(&gh, repo, key, reply, thread.as_ref())? {
        return Err(why);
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
        return Err(format!("{why:?}"));
    }
    keep::note_del(ctx.conn, REPLY_UNSURE, &at).map_err(|why| why.line)?;
    keep::note_put(ctx.conn, REPLY_POSTED_AT, &at, &clock::stamp(ctx.now))
        .map_err(|why| why.line)?;
    keep::posted_reply(ctx.conn, reply.id).map_err(|why| why.line)
}

/// Post what is due; a reply that fails stays due, and the ones after it wait for the next check. How many went up.
pub fn due(ctx: &mut Ctx, repo: &Repo, key: &str) -> usize {
    let Ok(replies) = keep::due_replies(ctx.conn, key) else {
        return 0;
    };
    let mut posted = 0;
    for reply in replies {
        match one(ctx, repo, key, &reply) {
            Ok(()) => {
                posted += 1;
                log::action(&format!("{key}: replied in {}", reply.thread));
            }
            Err(why) => {
                if why == reread::THERE {
                    // GitHub shows the thread answered by you: the reply is no longer due, the next one goes
                    let _ = keep::drop_draft(ctx.conn, key, &reply.thread);
                    log::action(&format!("{key}: reply in {} dropped: {why}", reply.thread));
                    continue;
                }
                log::action(&format!("{key}: a reply waits: {why}"));
                break;
            }
        }
    }
    posted
}
