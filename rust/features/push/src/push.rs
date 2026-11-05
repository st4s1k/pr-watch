//! The push job: fold the staged fixes into the PR's one commit (its message kept), push with a lease on the head its
//! owner read, post the replies, move the items, and end the job with its outcome.
use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::settings::{self, Repo};
use prw_core::wire::{refused, usage, Failure};
use prw_core::{keep, log};
use prw_pr::done;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::items;

use crate::lease::{self, Leased};
use crate::post;

/// How a push ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Pushed,
    LeaseLost,
}

impl Outcome {
    pub fn word(&self) -> &'static str {
        match self {
            Outcome::Pushed => "pushed",
            Outcome::LeaseLost => "lease_lost",
        }
    }
}

/// Run the push job `job` of `key` and end it: (how it ended, the done's answer).
pub fn run(
    ctx: &mut Ctx,
    state_dir: &Path,
    key: &str,
    job: &str,
) -> Result<(Outcome, Answer), Failure> {
    let (name, _) = crate::split(key)?;
    let repo = settings::repo(state_dir, name)
        .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
    let outcome = match keep::staged(ctx.conn, key)? {
        Some(staged) => {
            let branch = ctx.picture(key)?.branch;
            if branch.is_empty() {
                return Err(refused(format!(
                    "{key} has no branch kept: nothing to push to"
                )));
            }
            let git = Git::find().map_err(usage)?;
            let ids = staged_ids(ctx, key)?;
            let outcome = fold_and_push(&git, &staged, &branch).map_err(|why| {
                log::action(&format!("{key}: push failed: {why}"));
                usage(format!(
                    "{key}: the push failed, the next check tries again: {why}"
                ))
            })?;
            if outcome == Outcome::Pushed {
                let folder = Path::new(&staged.folder);
                if let Ok(head) = git.run(folder, &["rev-parse", "HEAD"]) {
                    lease::moved(ctx, key, &head, false)?;
                    record(ctx, key, &head, &ids)?;
                }
            }
            end(ctx, &repo, key, job, &outcome)?;
            outcome
        }
        None => Outcome::Pushed,
    };
    let answer = done::apply(ctx, key, outcome.word(), job)?;
    Ok((outcome, answer))
}

/// The ids of the items the staged fixes are for.
fn staged_ids(ctx: &Ctx, key: &str) -> Result<Vec<String>, Failure> {
    Ok(items::list(ctx, key)?
        .into_iter()
        .filter(|row| row.state == "staged")
        .map(|row| row.item)
        .collect())
}

/// The push the card's Push step lists: the head it made and the items it fixed (the note `pushed`, key: the PR).
fn record(ctx: &mut Ctx, key: &str, head: &str, ids: &[String]) -> Result<(), Failure> {
    let note = serde_json::json!({"sha": head, "ids": ids}).to_string();
    keep::note_put(ctx.conn, "pushed", key, &note)
}

/// The staged fixes become the PR's commit, and go up with a lease on the head that was read.
fn fold_and_push(git: &Git, staged: &keep::Staged, branch: &str) -> Result<Outcome, String> {
    let folder = Path::new(&staged.folder);
    let broken = |why| said(why);
    let nothing_staged = git.run(folder, &["diff", "--cached", "--quiet"]).is_ok();
    if !nothing_staged {
        git.run(folder, &["commit", "--amend", "--no-edit", "--quiet"])
            .map_err(broken)?;
    }
    let pushed = lease::push(git, folder, branch, &staged.head)?;
    Ok(match pushed {
        Leased::Pushed => Outcome::Pushed,
        Leased::Lost => Outcome::LeaseLost,
    })
}

/// What a push leaves behind: pushed, the items go to Pushed and the replies are posted; lost, the items are open
/// again and the replies, which told of fixes that did not go up, are dropped.
fn end(ctx: &mut Ctx, repo: &Repo, key: &str, job: &str, outcome: &Outcome) -> Result<(), Failure> {
    let event = match outcome {
        Outcome::Pushed => "push",
        Outcome::LeaseLost => "unstage",
    };
    for row in items::list(ctx, key)?
        .iter()
        .filter(|row| row.state == "staged")
    {
        let moved = items::mov(ctx, key, &row.item, event, "app", job, None);
        if let Err(why) = moved {
            log::action(&format!("{key}: item {} stays: {}", row.item, why.line));
        }
    }
    keep::clear_staged(ctx.conn, key)?;
    match outcome {
        Outcome::Pushed => {
            keep::replies_due(ctx.conn, key)?;
            post::due(ctx, repo, key);
        }
        Outcome::LeaseLost => keep::replies_drop(ctx.conn, key)?,
    }
    Ok(())
}
