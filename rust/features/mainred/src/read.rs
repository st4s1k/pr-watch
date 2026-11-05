//! One repo's read: the check runs on main's newest commit, GitHub's latest of each name.
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use prw_core::settings::Repo;
use serde_json::Value;

use crate::ci;
use crate::BRANCH;

const LIMIT: Duration = Duration::from_secs(60);

/// A failure on one line, as long as the Errors panel keeps.
fn said(failed: &Failed) -> String {
    let text = match failed {
        Failed::TimedOut => "gh did not answer in time".to_string(),
        Failed::Said(why) => why.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    text.chars().take(200).collect()
}

/// Main's CI of `repo` now, or the last state with what the read met. `before`: the last check's; `at`: a stamp.
pub fn read(gh: &Gh, repo: &Repo, before: Option<&Value>, at: &str) -> Value {
    let path = format!(
        "repos/{}/commits/{BRANCH}/check-runs?per_page=100",
        repo.repo
    );
    let args = ["api", &path, "--jq", ci::RUNS].map(String::from);
    let runs = gh
        .call(&repo.host, &args, LIMIT)
        .map_err(|why| said(&why))
        .and_then(|reply| {
            serde_json::from_str::<Vec<Value>>(&reply.out)
                .map_err(|_| "GitHub's answer was no list of checks".to_string())
        });
    match runs {
        Ok(runs) => ci::of(&runs, before, at),
        Err(why) => ci::failed(before, &why, at),
    }
}
