//! The trial merge at each check: your open PRs are merged into their base in prw's own clone, changing nothing, and
//! "behind" and "conflicts with main" become facts of the picture, from git instead of GitHub's lazy answer. A repo
//! with no clone yet gets it at the first trial, as the old app did, so the first check already knows a PR is behind.
use std::path::Path;

use prw_core::git::Git;
use prw_core::settings::{self, Repo};
use prw_core::{checkouts, log};
use prw_pr::picture::Picture;

use crate::retarget::default_branch;

/// Set `behind_main` and `conflicts` of each of your open PRs that the clone can judge.
pub fn run(state_dir: &Path, pictures: &mut [Picture]) {
    let Ok(git) = Git::find() else { return };
    for picture in pictures
        .iter_mut()
        .filter(|one| one.mine && !one.draft && !one.merged && !one.closed)
    {
        let Some(repo) = picture
            .key
            .split_once('#')
            .and_then(|(name, _)| settings::repo(state_dir, name))
        else {
            continue;
        };
        match look(&git, state_dir, &repo, picture) {
            Ok(Some((behind, conflicts))) => {
                picture.behind_main = behind;
                picture.conflicts = conflicts;
            }
            Ok(None) => {}
            Err(why) => log::action(&format!("{}: no trial merge: {why}", picture.key)),
        }
    }
}

/// (behind its base, conflicts with it) for the picture's head. None: it is not on the default branch (a PR on another
/// branch keeps GitHub's facts).
fn look(
    git: &Git,
    state_dir: &Path,
    repo: &Repo,
    picture: &Picture,
) -> Result<Option<(bool, bool)>, String> {
    let clone = checkouts::clone_fetch(git, state_dir, repo, &[&picture.base, &picture.branch])?;
    if picture.base != default_branch(git, &clone) {
        return Ok(None);
    }
    let base = format!("refs/remotes/origin/{}", picture.base);
    let have = format!("{}^{{commit}}", picture.head);
    if picture.head.is_empty() || git.run(&clone, &["cat-file", "-e", &have]).is_err() {
        return Err("its head is not fetched".into());
    }
    let behind = git
        .run(
            &clone,
            &["merge-base", "--is-ancestor", &base, &picture.head],
        )
        .is_err();
    let merges = git.merges(&clone, &base, &picture.head)?;
    Ok(Some((behind, !merges)))
}
