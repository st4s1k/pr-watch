//! The replies due of a PR, each posted once in its thread as a comment: never a review, never a verdict.
use std::time::Duration;

use prw_core::footer;
use prw_core::gh::Gh;
use prw_core::keep::{self, Reply};
use prw_core::log;
use prw_core::settings::Repo;
use prw_pr::engine::Ctx;

const LIMIT: Duration = Duration::from_secs(60);
const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";

/// Post one reply in its thread and keep that it is posted. Err: why GitHub did not take it; the reply stays.
pub fn one(ctx: &mut Ctx, repo: &Repo, reply: &Reply) -> Result<(), String> {
    let gh = Gh::find()?;
    let args = [
        "api".to_string(),
        "graphql".to_string(),
        "-f".to_string(),
        format!("query={REPLY}"),
        "-f".to_string(),
        format!("thread={}", reply.thread),
        "-f".to_string(),
        format!("body={}", footer::add(&reply.body, footer::SHORT)),
    ];
    gh.call(&repo.host, &args, LIMIT)
        .map_err(|why| format!("{why:?}"))?;
    keep::posted_reply(ctx.conn, reply.id).map_err(|why| why.line)
}

/// Post what is due; a reply that fails stays due, and the ones after it wait for the next check. How many went up.
pub fn due(ctx: &mut Ctx, repo: &Repo, key: &str) -> usize {
    let Ok(replies) = keep::due_replies(ctx.conn, key) else {
        return 0;
    };
    let mut posted = 0;
    for reply in replies {
        match one(ctx, repo, &reply) {
            Ok(()) => {
                posted += 1;
                log::action(&format!("{key}: replied in {}", reply.thread));
            }
            Err(why) => {
                log::action(&format!("{key}: a reply waits: {why}"));
                break;
            }
        }
    }
    posted
}
