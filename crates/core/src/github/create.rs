//! A PR opened on GitHub.
use std::path::Path;

use super::{Github, Wrote};
use crate::settings::Repo;

impl Github {
    /// `gh pr create` for `branch` onto `base`, ready for review (never a draft): `Done` holds the PR's address.
    pub fn create_pr(
        &self,
        repo: &Repo,
        branch: &str,
        base: &str,
        title: &str,
        body: &Path,
    ) -> Wrote {
        let wrote = self.write(
            repo,
            &[
                "pr",
                "create",
                "--repo",
                &repo.repo,
                "--base",
                base,
                "--head",
                branch,
                "--title",
                title,
                "--body-file",
                &body.to_string_lossy(),
            ],
        );
        match wrote {
            Wrote::Done(out) => Wrote::Done(out.lines().last().unwrap_or_default().trim().into()),
            other => other,
        }
    }
}
