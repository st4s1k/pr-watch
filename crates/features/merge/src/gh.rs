//! One gh call of a repo, with the limit every call has.
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use prw_core::settings::Repo;

const LIMIT: Duration = Duration::from_secs(60);

/// `gh <args>` on the repo's host; its stdout, or why not.
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn call(repo: &Repo, args: &[&str]) -> Result<String, Failed> {
    let gh = Gh::find().map_err(Failed::Said)?;
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    gh.call(&repo.host, &args, LIMIT).map(|reply| reply.out)
}

/// What a failed call said, on one line.
pub fn said(failed: &Failed) -> String {
    match failed {
        Failed::TimedOut => "gh did not answer in time".into(),
        Failed::Said(why) => why.clone(),
    }
}

/// No answer of GitHub's (the network, GitHub down, the rate limit): the next check tries again, nothing was refused.
pub fn unanswered(failed: &Failed) -> bool {
    match failed {
        Failed::TimedOut => true,
        Failed::Said(why) => {
            let why = why.to_lowercase();
            [
                "could not resolve",
                "connection",
                "timed out",
                "timeout",
                "rate limit",
                "try again",
                "network",
                "http 50",
                "tls",
                "gh cannot run",
            ]
            .iter()
            .any(|sign| why.contains(sign))
        }
    }
}
