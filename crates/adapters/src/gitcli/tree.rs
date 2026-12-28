use std::path::Path;

use super::GitCli;
use prw_core::git::Failed;
use prw_core::GitError;

pub(super) struct GitTree<'a> {
    pub(super) git: &'a GitCli,
}

impl GitTree<'_> {
    pub(super) fn tree_of(&self, dir: &Path, commit: &str) -> Result<String, Failed> {
        self.git.run(
            dir,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{commit}^{{tree}}"),
            ],
        )
    }

    pub(super) fn write_tree(&self, dir: &Path) -> Result<String, Failed> {
        self.git.run(dir, &["write-tree"])
    }

    pub(super) fn ls_tree(&self, dir: &Path, tree: &str) -> Result<Vec<(String, bool)>, Failed> {
        let (_, out) = self
            .git
            .read(dir, &["ls-tree", "-z", "--end-of-options", tree], &[])?;
        Ok(out
            .split('\0')
            .filter(|entry| !entry.is_empty())
            .filter_map(|entry| {
                entry
                    .split_once('\t')
                    .map(|(info, name)| (name.to_string(), info.split(' ').nth(1) == Some("tree")))
            })
            .collect())
    }

    pub(super) fn object_kind(&self, dir: &Path, object: &str) -> Result<String, Failed> {
        let (_, out) = self
            .git
            .read(dir, &["cat-file", "-t", "--end-of-options", object], &[])?;
        Ok(out.trim().to_string())
    }

    pub(super) fn show(&self, dir: &Path, rev: &str, path: &str) -> Result<String, Failed> {
        let (_, out) = self.git.read(
            dir,
            &[
                "show",
                "--no-ext-diff",
                "--no-textconv",
                "--end-of-options",
                &format!("{rev}:{path}"),
            ],
            &[],
        )?;
        Ok(out)
    }

    pub(super) fn save(
        &self,
        dir: &Path,
        rev: &str,
        path: &str,
        file: &Path,
    ) -> Result<(), Failed> {
        let raw = prw_core::process::run_raw(
            self.git.command(
                dir,
                &[
                    "show",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--end-of-options",
                    &format!("{rev}:{path}"),
                ],
            ),
            "git",
            self.git.local_limit,
        )?;
        if raw.code != 0 {
            let err = String::from_utf8_lossy(&raw.stderr);
            return Err(Failed::Said(
                err.lines()
                    .last()
                    .unwrap_or("git failed")
                    .trim()
                    .to_string(),
            ));
        }
        std::fs::write(file, &raw.stdout)
            .map_err(|why| Failed::Said(format!("{} was not written ({why})", file.display())))
    }

    pub(super) fn merge_tree(
        &self,
        dir: &Path,
        ours: &str,
        theirs: &str,
    ) -> Result<(String, Vec<String>), Failed> {
        let args = [
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            "--end-of-options",
            ours,
            theirs,
        ];
        let (_, out) = self.git.read(dir, &args, &[1])?;
        let mut lines = out.lines();
        let tree = lines.next().unwrap_or_default().to_string();
        let files = lines
            .take_while(|line| !line.is_empty())
            .map(String::from)
            .collect();
        Ok((tree, files))
    }

    pub(super) fn merges(&self, dir: &Path, base: &str, head: &str) -> Result<bool, GitError> {
        let raw = prw_core::process::run_raw(
            self.git.command(
                dir,
                &[
                    "merge-tree",
                    "--write-tree",
                    "--name-only",
                    "--no-messages",
                    "--end-of-options",
                    base,
                    head,
                ],
            ),
            "git",
            self.git.local_limit,
        )
        .map_err(|why| match why {
            Failed::TimedOut => GitError::Git(prw_core::git::said(Failed::TimedOut)),
            Failed::Halted(said) | Failed::Reach { why: said, .. } | Failed::Said(said) => {
                GitError::Git(said)
            }
        })?;
        match raw.code {
            0 => Ok(true),
            1 => Ok(false),
            _ => Err(GitError::Git(
                String::from_utf8_lossy(&raw.stderr).trim().to_string(),
            )),
        }
    }

    pub(super) fn merge_file(
        &self,
        mine: &Path,
        base: &Path,
        new: &Path,
    ) -> Result<String, Failed> {
        let args = [
            "merge-file",
            "-p",
            &mine.to_string_lossy(),
            &base.to_string_lossy(),
            &new.to_string_lossy(),
        ];
        let dir = mine.parent().unwrap_or(Path::new("."));
        self.git.read(dir, &args, &[]).map(|(_, merged)| merged)
    }

    pub(super) fn merge_ff(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.git.done(
            dir,
            &["merge", "--ff-only", "--quiet", "--end-of-options", target],
        )
    }
}
