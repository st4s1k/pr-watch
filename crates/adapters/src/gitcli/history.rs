use std::path::{Path, PathBuf};

use super::{parse_sha, GitCli, LIMIT};
use prw_core::git::Failed;
use prw_types::commitsha::CommitSha;

pub(super) struct GitHistory<'a> {
    pub(super) git: &'a GitCli,
}

impl GitHistory<'_> {
    fn outside(&self, dir: &Path, refs: &[&str]) -> Result<bool, Failed> {
        let args = [&["rev-list", "-1", "HEAD", "--not"], refs].concat();
        let (_, out) = self.git.read(dir, &args, &[])?;
        Ok(!out.trim().is_empty())
    }

    pub(super) fn head(&self, dir: &Path) -> Result<CommitSha, Failed> {
        self.git
            .run(dir, &["rev-parse", "HEAD"])
            .and_then(|sha| parse_sha(&sha))
    }

    pub(super) fn resolve(&self, dir: &Path, name: &str) -> Option<CommitSha> {
        self.git
            .ask(
                dir,
                &["rev-parse", "--verify", "-q", "--end-of-options", name],
            )
            .filter(|sha| !sha.is_empty())
            .and_then(|sha| sha.parse().ok())
    }

    pub(super) fn short_sha(&self, dir: &Path, rev: &str) -> Result<CommitSha, Failed> {
        self.git
            .run(dir, &["rev-parse", "--short", "--end-of-options", rev])
            .and_then(|sha| parse_sha(&sha))
    }

    pub(super) fn has_commit(&self, dir: &Path, sha: &CommitSha) -> bool {
        self.git.holds(
            dir,
            &[
                "cat-file",
                "-e",
                "--end-of-options",
                &format!("{sha}^{{commit}}"),
            ],
        )
    }

    pub(super) fn missing(&self, dir: &Path, shas: &[CommitSha]) -> Result<Vec<CommitSha>, Failed> {
        if shas.is_empty() {
            return Ok(Vec::new());
        }
        let asked: String = shas
            .iter()
            .flat_map(|sha| [sha.as_str(), "^{commit}\n"])
            .collect();
        let said = prw_core::process::run_with_input(
            self.git
                .command(dir, &["cat-file", "--batch-check=%(objecttype)"]),
            "git",
            LIMIT,
            &asked,
        )
        .map_err(GitCli::classify)?;
        let kinds: Vec<&str> = said.out.lines().collect();
        Ok(shas
            .iter()
            .enumerate()
            .filter(|(at, _)| kinds.get(*at) != Some(&"commit"))
            .map(|(_, sha)| sha.clone())
            .collect())
    }

    pub(super) fn is_ancestor(&self, dir: &Path, old: &str, new: &str) -> bool {
        self.git.holds(
            dir,
            &["merge-base", "--is-ancestor", "--end-of-options", old, new],
        )
    }

    pub(super) fn merge_base(&self, dir: &Path, one: &str, two: &str) -> Result<CommitSha, Failed> {
        self.git
            .run(dir, &["merge-base", "--end-of-options", one, two])
            .and_then(|sha| parse_sha(&sha))
    }

    pub(super) fn fork_point(&self, dir: &Path, branch: &str) -> Result<Option<CommitSha>, Failed> {
        let args = [
            "merge-base",
            "--fork-point",
            "--end-of-options",
            branch,
            "HEAD",
        ];
        let (code, out) = self.git.read(dir, &args, &[1])?;
        if code == 1 {
            return Ok(None);
        }
        parse_sha(out.trim()).map(Some)
    }

    pub(super) fn has_merge(&self, dir: &Path, base: &str, head: &str) -> Result<bool, Failed> {
        let range = format!("{base}..{head}");
        self.git
            .run(
                dir,
                &[
                    "rev-list",
                    "--merges",
                    "--max-count=1",
                    "--end-of-options",
                    &range,
                ],
            )
            .map(|listed| !listed.is_empty())
    }

    pub(super) fn cherry(
        &self,
        dir: &Path,
        upstream: &str,
        head: &str,
        limit: &str,
    ) -> Result<Vec<String>, Failed> {
        Ok(self
            .git
            .lines(dir, &["cherry", "--end-of-options", upstream, head, limit])?
            .iter()
            .filter_map(|line| line.strip_prefix("+ ").map(String::from))
            .collect())
    }

    pub(super) fn cherry_ahead(&self, dir: &Path, upstream: &str) -> Result<bool, Failed> {
        Ok(self
            .git
            .lines(dir, &["cherry", "--end-of-options", upstream, "HEAD"])?
            .iter()
            .any(|line| line.starts_with('+')))
    }

    pub(super) fn log(
        &self,
        dir: &Path,
        rev: &str,
        count: usize,
        path: Option<&str>,
    ) -> Result<String, Failed> {
        let count = count.to_string();
        let mut args = vec![
            "log",
            "-n",
            &count,
            "--date=short",
            "--format=%h %ad %an %s",
            "--end-of-options",
            rev,
        ];
        if let Some(path) = path {
            args.extend(["--", path]);
        }
        self.git.run(dir, &args)
    }

    pub(super) fn commit_lines(
        &self,
        dir: &Path,
        base: &str,
        head: &str,
    ) -> Result<Vec<String>, Failed> {
        let range = format!("{base}..{head}");
        self.git.lines(
            dir,
            &[
                "log",
                "--reverse",
                "--format=%ae%x09%at%x09%s",
                "--end-of-options",
                &range,
            ],
        )
    }

    pub(super) fn commits_between(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
    ) -> Result<Vec<CommitSha>, Failed> {
        let range = format!("{from}..{to}");
        self.git
            .lines(
                dir,
                &["rev-list", "--topo-order", "--end-of-options", &range],
            )?
            .iter()
            .map(|sha| parse_sha(sha))
            .collect()
    }

    pub(super) fn count(&self, dir: &Path, from: &str, to: &str) -> Result<u32, Failed> {
        let range = format!("{from}..{to}");
        let said = self
            .git
            .run(dir, &["rev-list", "--count", "--end-of-options", &range])?;
        said.parse()
            .map_err(|_| Failed::Said(format!("git counted {said:?}")))
    }

    pub(super) fn titles(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
        most: usize,
    ) -> Result<Vec<(String, String)>, Failed> {
        let most = format!("--max-count={most}");
        let range = format!("{from}..{to}");
        Ok(self
            .git
            .lines(
                dir,
                &[
                    "log",
                    &most,
                    "--format=%h%x09%s",
                    "--end-of-options",
                    &range,
                ],
            )?
            .iter()
            .filter_map(|line| line.split_once('\t'))
            .map(|(sha, title)| (sha.to_string(), title.to_string()))
            .collect())
    }

    pub(super) fn message(&self, dir: &Path, rev: &str) -> Result<String, Failed> {
        self.git
            .run(dir, &["log", "-1", "--format=%B", "--end-of-options", rev])
    }

    pub(super) fn amend(&self, dir: &Path, message: Option<String>) -> Result<(), Failed> {
        match message {
            Some(text) => self
                .git
                .done(dir, &["commit", "--amend", "--quiet", "-m", &text]),
            None => self
                .git
                .done(dir, &["commit", "--amend", "--no-edit", "--quiet"]),
        }
    }

    pub(super) fn commit_file(&self, dir: &Path, message: &Path) -> Result<(), Failed> {
        let message = message.to_string_lossy();
        self.git.done(dir, &["commit", "--quiet", "-F", &message])
    }

    pub(super) fn top_level(&self, dir: &Path) -> Option<PathBuf> {
        self.git
            .run(dir, &["rev-parse", "--show-toplevel"])
            .ok()
            .map(PathBuf::from)
    }

    pub(super) fn prefix(&self, dir: &Path) -> Result<String, Failed> {
        self.git.run(dir, &["rev-parse", "--show-prefix"])
    }

    pub(super) fn current_branch(&self, dir: &Path) -> Option<String> {
        self.git
            .run(dir, &["symbolic-ref", "--short", "-q", "HEAD"])
            .ok()
            .filter(|branch| !branch.is_empty())
    }

    pub(super) fn default_branch(&self, dir: &Path) -> String {
        self.git
            .run(
                dir,
                &[
                    "symbolic-ref",
                    "--quiet",
                    "--short",
                    "refs/remotes/origin/HEAD",
                ],
            )
            .ok()
            .and_then(|name| name.strip_prefix("origin/").map(String::from))
            .unwrap_or_else(|| "main".into())
    }

    pub(super) fn newest_tag(&self, dir: &Path) -> Option<String> {
        self.git
            .run(
                dir,
                &["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"],
            )
            .ok()
    }

    pub(super) fn tags_merged(&self, dir: &Path, into: &str) -> Result<Vec<String>, Failed> {
        self.git
            .lines(dir, &["tag", "--list", "v*", "--merged", into])
    }

    pub(super) fn upstream_branch(&self, dir: &Path) -> Result<String, Failed> {
        self.git.run(
            dir,
            &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
        )
    }

    pub(super) fn head_remote(&self, dir: &Path) -> Option<String> {
        let current = self
            .git
            .run(dir, &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_default();
        self.git
            .run(dir, &["config", &format!("branch.{current}.remote")])
            .ok()
            .filter(|remote| !remote.is_empty())
    }

    pub(super) fn unpushed(&self, dir: &Path) -> Result<bool, Failed> {
        self.outside(dir, &["--remotes"])
    }

    pub(super) fn unbranched(&self, dir: &Path) -> Result<bool, Failed> {
        self.outside(dir, &["--branches", "--remotes"])
    }

    pub(super) fn move_branch(
        &self,
        dir: &Path,
        branch: &str,
        new: &CommitSha,
        old: &CommitSha,
    ) -> bool {
        let reference = format!("refs/heads/{branch}");
        self.git.holds(
            dir,
            &[
                "update-ref",
                "-m",
                "PR Watch: the pushed head",
                &reference,
                new.as_str(),
                old.as_str(),
            ],
        )
    }

    pub(super) fn detach(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.git.done(
            dir,
            &[
                "checkout",
                "--quiet",
                "--detach",
                "--end-of-options",
                target,
            ],
        )
    }

    pub(super) fn force_detach(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.git.done(
            dir,
            &[
                "checkout",
                "--quiet",
                "--force",
                "--detach",
                "--end-of-options",
                target,
            ],
        )
    }

    pub(super) fn checkout_branch(
        &self,
        dir: &Path,
        branch: &str,
        target: &str,
    ) -> Result<(), Failed> {
        self.git.done(
            dir,
            &[
                "checkout",
                "--quiet",
                "--no-track",
                "-B",
                branch,
                "--end-of-options",
                target,
            ],
        )
    }
}
