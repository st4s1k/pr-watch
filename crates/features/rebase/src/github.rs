//! What the rebase writes and asks on GitHub, through `gh`: the base set to main after the PR under it merged, the
//! comment after a push. Each is one call with the limit every call has.
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use prw_core::settings::Repo;
use serde_json::Value;

const LIMIT: Duration = Duration::from_secs(60);

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn call(repo: &Repo, args: &[&str]) -> Result<String, String> {
    let gh = Gh::find()?;
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    gh.call(&repo.host, &args, LIMIT)
        .map(|reply| reply.out)
        .map_err(|failed| match failed {
            Failed::TimedOut => "gh did not answer in time".to_string(),
            Failed::Said(why) => why,
        })
}

/// The merged PR of yours that `branch` belonged to, when no PR is open on it: its number and last head. None when an
/// open PR has the branch, none ever had it, or its newest PR is someone else's or did not merge into `default`.
pub fn merged_under(
    repo: &Repo,
    branch: &str,
    default: &str,
) -> Result<Option<(u64, String)>, String> {
    let fields = "number,state,author,headRefOid,baseRefName,isCrossRepository";
    let listed = call(
        repo,
        &[
            "pr", "list", "-R", &repo.repo, "--head", branch, "--state", "all", "--limit", "10",
            "--json", fields,
        ],
    )?;
    let listed: Value = serde_json::from_str(&listed).map_err(|why| why.to_string())?;
    let own: Vec<&Value> = listed
        .as_array()
        .into_iter()
        .flatten()
        .filter(|one| one["isCrossRepository"] != true)
        .collect();
    if own.iter().any(|one| one["state"] == "OPEN") {
        return Ok(None);
    }
    let Some(newest) = own.iter().max_by_key(|one| one["number"].as_u64()) else {
        return Ok(None);
    };
    let by_you = newest["state"] == "MERGED"
        && newest["baseRefName"] == default
        && newest["author"]["login"] == repo.me.as_str();
    Ok(by_you.then(|| {
        (
            newest["number"].as_u64().unwrap_or(0),
            newest["headRefOid"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    }))
}

/// `gh pr edit <number> --base <base>`: the write that moves a stranded PR onto main.
pub fn set_base(repo: &Repo, number: u64, base: &str) -> Result<(), String> {
    let number = number.to_string();
    call(
        repo,
        &["pr", "edit", &number, "-R", &repo.repo, "--base", base],
    )
    .map(drop)
}

/// One comment in the PR's conversation.
pub fn comment(repo: &Repo, number: u64, body: &str) -> Result<(), String> {
    let path = format!("repos/{}/issues/{number}/comments", repo.repo);
    call(
        repo,
        &["api", "-X", "POST", &path, "-f", &format!("body={body}")],
    )
    .map(drop)
}

/// The commits of the PR (the first 100) as (GitHub login, author email) each: who made them. A commit GitHub cannot
/// tie to an account has no login.
pub fn commits(repo: &Repo, number: u64) -> Result<Vec<(String, String)>, String> {
    let path = format!("repos/{}/pulls/{number}/commits?per_page=100", repo.repo);
    let listed: Value =
        serde_json::from_str(&call(repo, &["api", &path])?).map_err(|why| why.to_string())?;
    let text = |commit: &Value, at: &[&str]| {
        at.iter()
            .fold(commit, |here, name| &here[*name])
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    Ok(listed
        .as_array()
        .into_iter()
        .flatten()
        .map(|commit| {
            (
                text(commit, &["author", "login"]),
                text(commit, &["commit", "author", "email"]),
            )
        })
        .collect())
}
