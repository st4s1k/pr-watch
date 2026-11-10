//! `prw checkout <repo> <pr>`: the PR's worktree, at the head its picture says, made if it is not there. It prints the
//! folder: the one place the fix is made.
use prw_core::prkey::PrKey;
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::settings::Repo;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{checkouts, settings};
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;

/// True while a live session works in the PR's worktree.
fn session_in(ctx: &Ctx, place: &Path) -> bool {
    let place = place.to_string_lossy();
    prw_sessions::record::live(ctx.conn)
        .unwrap_or_default()
        .iter()
        .any(|session| session.folder == place)
}

/// The PR's worktree at the head of its picture: `checkouts::ensure`, told whether a session lives in it.
pub fn ensure(
    ctx: &Ctx,
    state_dir: &Path,
    repo: &Repo,
    number: u64,
    picture: &Picture,
) -> Result<PathBuf, String> {
    let git = Git::find()?;
    let live = session_in(ctx, &checkouts::worktree(state_dir, &repo.name, number));
    checkouts::ensure(
        &git,
        state_dir,
        repo,
        number,
        (&picture.branch, &picture.head),
        live,
    )
}

pub fn run(ctx: &Ctx, state_dir: &Path, repo: &str, number: u64) -> Result<PathBuf, Failure> {
    let (watched, picture) = of(ctx, state_dir, repo, number)?;
    ensure(ctx, state_dir, &watched, number, &picture).map_err(refused)
}

/// The watched repo and the picture of a PR whose checkout is asked for.
fn of(ctx: &Ctx, state_dir: &Path, repo: &str, number: u64) -> Result<(Repo, Picture), Failure> {
    let key = PrKey::new(repo, number).to_string();
    let watched = settings::repo(state_dir, repo)
        .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
    let picture = ctx.picture(&key)?;
    if picture.branch.is_empty() {
        return Err(refused(format!(
            "{key} has no picture kept: no branch to check out"
        )));
    }
    Ok((watched, picture))
}

/// What a press on a checkout's unsaved changes does.
#[derive(Clone, Copy)]
pub enum Press {
    Keep,
    Throw,
}

/// Keep or Throw away the unsaved changes of a PR's checkout that no session works in. A live session's checkout is
/// its owner's: the press is refused.
pub fn press(
    ctx: &Ctx,
    state_dir: &Path,
    (repo, number): (&str, u64),
    how: Press,
) -> Result<PathBuf, Failure> {
    let (watched, picture) = of(ctx, state_dir, repo, number)?;
    if session_in(ctx, &checkouts::worktree(state_dir, repo, number)) {
        return Err(refused(format!(
            "a session works in {repo} #{number}: its owner is working there"
        )));
    }
    let git = Git::find().map_err(usage)?;
    let at = (picture.branch.as_str(), picture.head.as_str());
    match how {
        Press::Keep => checkouts::keep(&git, state_dir, &watched, number, at),
        Press::Throw => checkouts::throw_away(&git, state_dir, &watched, number, at),
    }
    .map_err(refused)
}
