//! The one way PR Watch writes a branch: a push with a lease on the head its owner read. If someone pushed since, the
//! lease is lost and nothing is pushed.
use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::keep;
use prw_core::wire::Failure;
use prw_pr::engine::{Ctx, PR};

/// How a push with a lease ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leased {
    Pushed,
    /// The branch is not at the head that was read: nothing was pushed.
    Lost,
}

/// How a push ended for the push job: it also tells a push the remote refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    Pushed,
    Lost,
    /// The remote is still at the head that was read and answered no: git's words.
    Refused(String),
}

/// The words of a failure that is no refusal: this Mac cannot reach the host, the host is down or limits calls, or the
/// login is gone. Such a push is tried again by the next check.
fn network(text: &str) -> bool {
    const WORDS: [&str; 20] = [
        "could not resolve host",
        "connection",
        "connect to",
        "timed out",
        "timeout",
        "took too long",
        "network",
        "unreachable",
        "tls handshake",
        "early eof",
        "hung up",
        "rpc failed",
        "http 50",
        "bad gateway",
        "service unavailable",
        "rate limit",
        "http 429",
        "could not read username",
        "authentication failed",
        "http 401",
    ];
    let low = text.to_lowercase();
    !low.contains("[remote rejected]") && WORDS.iter().any(|word| low.contains(word))
}

/// Push the folder's HEAD to `branch` with a lease on `read`, and say how it ended. A push that failed with the remote
/// still at `read` is a refusal, unless it failed on the network: that is an error, the next check tries again.
pub fn send(git: &Git, folder: &Path, branch: &str, read: &str) -> Result<Sent, String> {
    let target = format!("HEAD:refs/heads/{branch}");
    let lease = format!("--force-with-lease=refs/heads/{branch}:{read}");
    match git.run(folder, &["push", "--quiet", &lease, "origin", &target]) {
        Ok(_) => Ok(Sent::Pushed),
        Err(why) => {
            let remote = format!("refs/heads/{branch}");
            let now = git
                .run(folder, &["ls-remote", "origin", &remote])
                .map_err(said)?;
            if now.split_whitespace().next() != Some(read) {
                return Ok(Sent::Lost);
            }
            let words = said(why);
            if network(&words) {
                Err(words)
            } else {
                Ok(Sent::Refused(words))
            }
        }
    }
}

/// `send` for a caller that tries again on any failure (a rebase): a refusal is an error too.
pub fn push(git: &Git, folder: &Path, branch: &str, read: &str) -> Result<Leased, String> {
    match send(git, folder, branch, read)? {
        Sent::Pushed => Ok(Leased::Pushed),
        Sent::Lost => Ok(Leased::Lost),
        Sent::Refused(words) => Err(words),
    }
}

/// The PR's head is what was just pushed: the kept picture says so until the next check reads GitHub. A rebase's push
/// (`level`) also leaves the PR level with its base, so a review that ends before then does not send it back to
/// Behind main.
pub fn moved(ctx: &mut Ctx, key: &str, head: &str, level: bool) -> Result<(), Failure> {
    let Some(facts) = keep::picture(ctx.conn, PR, key)? else {
        return Ok(());
    };
    let Ok(mut picture) = serde_json::from_str::<prw_pr::picture::Picture>(&facts) else {
        return Ok(());
    };
    picture.head = head.into();
    picture.behind_main &= !level;
    let at = keep::picture_at(ctx.conn, PR, key)?.unwrap_or(ctx.now);
    let kept = serde_json::to_string(&picture).unwrap_or(facts);
    keep::put_picture(ctx.conn, PR, key, at, &kept)
}
