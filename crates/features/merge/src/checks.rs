//! Check failing. Main's own checks are read before a check settles the PRs (a red base blames no PR); a required check
//! that is red runs again once at each head; still red at the next check, the check session starts in the PR's
//! worktree. Its words: `prw check-staged` (the fixes pushed like any fix) and `prw check-call` (your call).
use std::path::Path;

use prw_core::settings::{self, Repo};
use prw_core::wire::{refused, Failure};
use prw_core::{door, keep, log};
use prw_guard::Kind;
use prw_pr::done;
use prw_pr::engine::{main_key, Ctx, MAIN_RED, PR, RERUN};
use prw_pr::picture::Picture;
use prw_pr::pictures::open_keys;
use prw_pr::request::PullRequest;
use prw_sessions::launch::{self, Started};
use prw_sessions::options::Job;
use prw_sessions::owner;
use serde_json::Value;

use crate::gh;

const FAILED_ON_MAIN: &str =
    "[.check_runs[] | select(.conclusion == \"failure\" or .conclusion == \"timed_out\")] | length";

fn repo_of(state_dir: &Path, key: &str) -> Option<Repo> {
    key.split_once('#')
        .and_then(|(name, _)| settings::repo(state_dir, name))
}

fn red(picture: &Picture) -> bool {
    picture.mine
        && !picture.draft
        && !picture.merged
        && !picture.closed
        && picture.checks.failing > 0
}

/// Before the check settles: for each base branch a PR of yours with a red required check is built on, whether the
/// branch's own checks are red. Main's come from the check's own read of it (prw-mainred), any other base is read
/// once; no answer leaves what was known.
pub fn main(ctx: &mut Ctx, state_dir: &Path, pictures: &[Picture]) {
    let mut seen: Vec<String> = Vec::new();
    for picture in pictures.iter().filter(|picture| red(picture)) {
        let name = main_key(&picture.key, &picture.base);
        let Some(repo) = repo_of(state_dir, &picture.key) else {
            continue;
        };
        if seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        let blocked = if picture.base == prw_mainred::BRANCH {
            prw_mainred::red(ctx.conn, &repo.name)
        } else {
            base_red(&repo, &picture.base, &name)
        };
        let kept = match blocked {
            None => continue,
            Some(true) => keep::note_put(ctx.conn, MAIN_RED, &name, "1"),
            Some(false) => keep::note_del(ctx.conn, MAIN_RED, &name),
        };
        if let Err(why) = kept {
            log::action(&why.line);
        }
    }
}

/// Whether a base branch other than main has failing checks: one read; None when it was not read.
fn base_red(repo: &Repo, base: &str, name: &str) -> Option<bool> {
    let path = format!("repos/{}/commits/{base}/check-runs?per_page=100", repo.repo);
    match gh::call(repo, &["api", &path, "--jq", FAILED_ON_MAIN]) {
        Ok(out) => Some(out.trim().parse::<u64>().unwrap_or(0) > 0),
        Err(why) => {
            log::action(&format!(
                "{name}: its checks were not read: {}",
                gh::said(&why)
            ));
            None
        }
    }
}

/// After the check settled: each red required check not yet run again at its head runs again, once.
pub fn rerun(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    for key in open_keys(ctx)? {
        let picture = ctx.picture(&key)?;
        let Some(repo) = repo_of(state_dir, &key)
            .filter(|_| red(&picture) && picture.rerun_due && !picture.main_red)
        else {
            continue;
        };
        let runs = gh::call(
            &repo,
            &[
                "run",
                "list",
                "-R",
                &repo.repo,
                "--commit",
                &picture.head,
                "--status",
                "failure",
                "--json",
                "databaseId",
                "--jq",
                ".[].databaseId",
            ],
        );
        let runs = match runs {
            Ok(out) => out,
            Err(why) => {
                log::action(&format!(
                    "{key}: its failed runs were not listed: {}",
                    gh::said(&why)
                ));
                continue;
            }
        };
        for id in runs.split_whitespace() {
            match gh::call(&repo, &["run", "rerun", id, "-R", &repo.repo, "--failed"]) {
                Ok(_) => log::action(&format!("{key}: run {id} runs again")),
                Err(why) => log::action(&format!(
                    "{key}: run {id} was not run again: {}",
                    gh::said(&why)
                )),
            }
        }
        keep::note_put(ctx.conn, RERUN, &key, &picture.head)?;
    }
    Ok(())
}

/// Re-run on a failing check's row (`repo`, `pr`, `check`): `gh run rerun <run> --failed` for the check's Actions run,
/// on a PR of yours. `(ok, message)` in the toast's words.
pub fn press(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> (bool, String) {
    let (name, number) = (
        request["repo"].as_str().unwrap_or_default(),
        request["pr"].as_u64().unwrap_or_default(),
    );
    let key = prw_push::key_of(name, number);
    let (toast, check) = (
        format!("{name} #{number}"),
        request["check"].as_str().unwrap_or_default(),
    );
    let picture = match ctx.picture(&key) {
        Ok(picture) if picture.mine && red(&picture) => picture,
        _ => {
            return (
                false,
                format!("{toast} is not one of your PRs with a red check"),
            )
        }
    };
    let Some(row) = picture.checks.rows.iter().find(|row| row.name == check) else {
        return (
            false,
            format!(
                "{toast}: {} does not fail now",
                if check.is_empty() {
                    "which check?"
                } else {
                    check
                }
            ),
        );
    };
    let Some(run) = row.run() else {
        return (
            false,
            format!("{toast}: {check} is not a GitHub Actions run: re-run it where it runs"),
        );
    };
    let Some(repo) = repo_of(state_dir, &key) else {
        return (false, format!("{toast}: which repo?"));
    };
    match gh::call(&repo, &["run", "rerun", run, "-R", &repo.repo, "--failed"]) {
        Ok(_) => {
            log::action(&format!("{key}: run {run} of {check} runs again, by you"));
            (true, format!("{toast}: {check}'s failed jobs run again"))
        }
        Err(why) => (
            false,
            format!("{toast}: {check} not re-run: {}", gh::said(&why)),
        ),
    }
}

fn brief(key: &str) -> String {
    let (repo, number) = key.split_once('#').unwrap_or((key, ""));
    format!(
        "PR Watch ran the red required check of {key} again and it is still red. Read the failed run's log, find why it \
         fails, make the smallest fix with a test, run the repo's tests and `git add` the files, then run `prw \
         check-staged {repo} {number}`. If it is not yours to settle (a secret, an outage, a flaky test), run `prw \
         check-call {repo} {number} \"<why>\"`."
    )
}

/// The check session of each PR in Check failing: started once in the PR's worktree.
pub fn sessions(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    for key in open_keys(ctx)? {
        let Some(kept) = door::read(ctx.conn, PR, &key)?
            .filter(|kept| kept.state == "check_failing" && kept.job.starts_with("check-"))
        else {
            continue;
        };
        let picture = ctx.picture(&key)?;
        if let Some(claim) = owner::held(
            ctx.conn,
            state_dir,
            (&key, &picture.ticket, &picture.branch),
        ) {
            log::action(&format!("{key}: left alone: {claim}"));
            continue;
        }
        match start(ctx, state_dir, &key, &picture) {
            Ok(said) => log::action(&format!("{key}: {said}")),
            Err(why) => log::action(&format!("{key}: no check session ({}): {why}", kept.job)),
        }
    }
    Ok(())
}

fn start(ctx: &mut Ctx, state_dir: &Path, key: &str, picture: &Picture) -> Result<String, String> {
    let (repo, number) = prw_push::split(key).map_err(|why| why.line)?;
    let folder = prw_push::checkout::run(ctx, state_dir, repo, number).map_err(|why| why.line)?;
    let (number, text) = (number.to_string(), brief(key));
    let job = Job {
        kind: Kind::Check,
        repo,
        pr: &number,
        ticket: &picture.ticket,
        folder: Some(folder),
        input: &text,
    };
    match launch::start(state_dir, &job)? {
        Started::Started(id) => Ok(format!("the check session {id} started")),
        Started::Has(id) => Ok(format!("{id} holds it already")),
    }
}

/// `prw check-call <repo> <pr> <why>`: not the session's to settle. The PR is your call.
pub fn call(ctx: &mut Ctx, (repo, number): (&str, u64), why: &str) -> Result<String, Failure> {
    let key = prw_push::key_of(repo, number);
    let kept = PullRequest::load(ctx, &key)?.into_kept();
    if kept.state != "check_failing" || !kept.job.starts_with("check-") {
        return Err(refused(format!(
            "no check job runs on {key}: it is {}",
            ctx.word(&kept.state)
        )));
    }
    keep::note_put(ctx.conn, "call", &key, why)?;
    log::action(&format!("{key}: check: your call: {why}"));
    done::apply(ctx, &key, "told_you", &kept.job)?;
    Ok(format!("{key}: your call: {why}\n"))
}
