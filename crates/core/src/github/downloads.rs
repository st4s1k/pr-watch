//! The files GitHub hands out: a release's archive, and a repo's clone.
use std::path::Path;
use std::time::Duration;

use super::{said, Github};
use crate::gh::Failed;
use crate::settings::Repo;

/// The limit of a download: an archive is far bigger than any answer.
const DOWNLOAD: Duration = Duration::from_secs(900);

/// The limit of a clone.
const CLONE: Duration = Duration::from_secs(600);

impl Github {
    /// The file `name` of release `tag` of `repo` on `host`, saved in `folder` over what is there. Err: why not.
    pub fn download(
        &self,
        host: &str,
        repo: &str,
        tag: &str,
        name: &str,
        folder: &Path,
    ) -> Result<(), String> {
        let args: Vec<String> = [
            "release",
            "download",
            tag,
            "-R",
            &format!("{host}/{repo}"),
            "-p",
            name,
            "-D",
            &folder.to_string_lossy(),
            "--clobber",
        ]
        .map(String::from)
        .to_vec();
        self.read_within(host, &args, DOWNLOAD)
            .map(drop)
            .map_err(|failed| said(&failed))
    }

    /// `repo` cloned into `target` with no checkout (a worktree is made from it later).
    pub fn clone_repo(&self, repo: &Repo, target: &str) -> Result<(), Failed> {
        let args: Vec<String> = [
            "repo",
            "clone",
            &repo.repo,
            target,
            "--",
            "--quiet",
            "--no-checkout",
        ]
        .map(String::from)
        .into();
        self.read_within(repo.host_or_default(), &args, CLONE)
            .map(drop)
    }
}
