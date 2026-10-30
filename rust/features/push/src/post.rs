//! The replies due of a PR, each posted once in its thread as a comment: never a review, never a verdict.
use std::time::Duration;

use prw_core::gh::Gh;
use prw_core::settings::Repo;
use prw_core::{keep, log};
use prw_pr::engine::Ctx;

const LIMIT: Duration = Duration::from_secs(60);
const REPLY: &str = "mutation($thread: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }";

/// Post what is due; a reply that fails stays due, and the ones after it wait for the next check.
pub fn due(ctx: &mut Ctx, repo: &Repo, key: &str) {
    let Ok(replies) = keep::due_replies(ctx.conn, key) else {
        return;
    };
    if replies.is_empty() {
        return;
    }
    let gh = match Gh::find() {
        Ok(gh) => gh,
        Err(why) => return log::action(&format!("{key}: replies wait: {why}")),
    };
    for reply in replies {
        let args = [
            "api".to_string(),
            "graphql".to_string(),
            "-f".to_string(),
            format!("query={REPLY}"),
            "-f".to_string(),
            format!("thread={}", reply.thread),
            "-f".to_string(),
            format!("body={}", reply.body),
        ];
        match gh.call(&repo.host, &args, LIMIT) {
            Ok(_) => {
                let _ = keep::posted_reply(ctx.conn, reply.id);
                log::action(&format!("{key}: replied in {}", reply.thread));
            }
            Err(why) => {
                log::action(&format!("{key}: a reply waits: {why:?}"));
                return;
            }
        }
    }
}
