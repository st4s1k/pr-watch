//! The check runs on one commit of main (its newest, or a merge commit), GitHub's latest of each name.
use prw_core::github::Github;
use prw_core::settings::Repo;
use serde_json::Value;

use super::ci;

/// A failure on one line, as long as the Errors panel keeps.
fn said(why: &str) -> String {
    let text = why.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(200).collect()
}

/// Main's CI of `repo` on `commit` now, or the last state with what the read met. `before`: the last check's; `at`: a stamp.
pub fn read(github: &Github, repo: &Repo, commit: &str, before: Option<&Value>, at: &str) -> Value {
    let path = format!(
        "repos/{}/commits/{commit}/check-runs?per_page=100",
        repo.repo
    );
    let runs = github
        .read(repo, &["api", &path, "--jq", ci::RUNS])
        .map_err(|why| said(&why.to_string()))
        .and_then(|out| {
            serde_json::from_str::<Vec<Value>>(&out)
                .map_err(|_| "GitHub's answer was no list of checks".to_string())
        });
    match runs {
        Ok(runs) => ci::of(&runs, before, at),
        Err(why) => ci::failed(before, &why, at),
    }
}
