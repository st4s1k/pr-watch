//! Behind main, owned by the app: the PR's worktree rebased on its base's head, pushed with a lease on the head its
//! owner read. A PR built on another of yours follows that one (it waits while that one is behind, in conflict or
//! being pushed, and then moves only its own commits). Clean: done(rebased). A conflict git cannot replay: done(conflict)
//! and the rebase stays stopped for the conflict session.
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::settings::{self, Repo};
use prw_core::wire::{refused, usage, Failure};
use prw_core::{checkouts, door, keep, log};
use prw_pr::done;
use prw_pr::engine::{Answer, Ctx, PR};
use prw_pr::picture::Picture;
use prw_push::lease::{self, Leased};

use crate::attempt::{self, Attempt};

/// The note that keeps the head a rebased PR had before the rebase, for the PRs built on it.
const FROM: &str = "rebased-from";

/// What a rebase came to.
pub enum Ran {
    Done(Answer, &'static str),
    /// Not now: why.
    Waits(String),
}

/// The states whose owner has the branch of a PR: a PR built on it waits.
const HOLDING: [&str; 4] = ["behind_main", "conflicts_with_main", "pushing", "staged"];

/// The repo, the git and the PR's number of `key`.
pub fn tools(state_dir: &Path, key: &str) -> Result<(Repo, Git, u64), Failure> {
    let (name, number) = prw_push::split(key)?;
    let repo = settings::repo(state_dir, name)
        .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
    Ok((repo, Git::find().map_err(usage)?, number))
}

/// Run the rebase of `key`, which must be in Behind main with its job.
pub fn run(ctx: &mut Ctx, state_dir: &Path, key: &str) -> Result<Ran, Failure> {
    let (kept, _) = ctx.row(key)?;
    if kept.state != "behind_main" || !kept.job.starts_with("rebase-") {
        return Err(refused(format!(
            "no rebase runs on {key}: it is {}",
            ctx.word(&kept.state)
        )));
    }
    let picture = ctx.picture(key)?;
    let built_on = crate::base_of(ctx, &picture)?;
    if let Some((base, _)) = &built_on {
        let state = door::read(ctx.conn, PR, base)?.map_or(String::new(), |one| one.state);
        if HOLDING.contains(&state.as_str()) {
            return Ok(Ran::Waits(format!(
                "{key} is built on {base}, which is {} first",
                ctx.word(&state).to_lowercase()
            )));
        }
    }
    let (repo, git, number) = tools(state_dir, key)?;
    let folder = checkouts::ensure(
        &git,
        state_dir,
        &repo,
        number,
        &picture.branch,
        &picture.head,
    )
    .map_err(refused)?;
    checkouts::clone_fetch(&git, state_dir, &repo, &[&picture.base]).map_err(usage)?;
    let upstream = format!("refs/remotes/origin/{}", picture.base);
    let since = built_on
        .as_ref()
        .and_then(|(base, _)| keep::note_get(ctx.conn, FROM, base).ok().flatten())
        .filter(|old| {
            git.run(&folder, &["merge-base", "--is-ancestor", old, "HEAD"])
                .is_ok()
        });
    let tried = attempt::start(&git, &folder, &upstream, since.as_deref()).map_err(usage)?;
    match tried {
        Attempt::Clean => ended(ctx, &git, (&folder, &picture), "rebase", &kept.job),
        Attempt::Stopped(files) => {
            log::action(&format!(
                "{key}: the rebase stopped on {}: Conflicts with main",
                files.join(", ")
            ));
            let answer = done::apply(ctx, key, "conflict", &kept.job)?;
            Ok(Ran::Done(answer, "conflict"))
        }
    }
}

/// A rebase that went through (git did it or the conflict session did): pushed with a lease on the head that was
/// read, and the job ends with how the push came out. `kind` is the job's: `rebase` or `conflict`.
pub fn ended(
    ctx: &mut Ctx,
    git: &Git,
    (folder, picture): (&PathBuf, &Picture),
    kind: &str,
    job: &str,
) -> Result<Ran, Failure> {
    let key = picture.key.as_str();
    let pushed = lease::push(git, folder, &picture.branch, &picture.head).map_err(|why| {
        log::action(&format!("{key}: push failed: {why}"));
        usage(format!(
            "{key}: the push failed, the next check tries again: {why}"
        ))
    })?;
    let (word, said) = match (pushed, kind) {
        (Leased::Pushed, "rebase") => ("rebased", "rebased"),
        (Leased::Pushed, _) => ("solved", "solved"),
        (Leased::Lost, "rebase") => ("lease_lost", "rebase lease lost"),
        (Leased::Lost, _) => ("lease_lost", "conflict lease lost"),
    };
    if pushed == Leased::Pushed {
        if let Ok(head) = git.run(folder, &["rev-parse", "HEAD"]) {
            lease::moved(ctx, key, &head)?;
        }
        keep::note_put(ctx.conn, FROM, key, &picture.head)?;
    }
    log::action(&format!("{key}: {said}"));
    let answer = done::apply(ctx, key, word, job)?;
    Ok(Ran::Done(answer, said))
}
