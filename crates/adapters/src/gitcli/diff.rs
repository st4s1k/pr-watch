use std::path::Path;

use super::{reject_flag, GitCli};
use prw_core::git::{Failed, Files};
use prw_types::commitsha::CommitSha;

const GREP_VALUED: [&str; 9] = [
    "-e",
    "-A",
    "-B",
    "-C",
    "-m",
    "--after-context",
    "--before-context",
    "--context",
    "--max-count",
];

pub(super) struct GitDiff<'a> {
    pub(super) git: &'a GitCli,
}

impl GitDiff<'_> {
    fn changed_files(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        let args = [
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=all",
        ];
        self.status_paths(dir, &args)
    }

    fn tracked_files(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        let args = [
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
        ];
        Ok(self
            .status_paths(dir, &args)?
            .iter()
            .flat_map(|paths| paths.split(" -> ").map(String::from))
            .collect())
    }

    fn status_paths(&self, dir: &Path, args: &[&str]) -> Result<Vec<String>, Failed> {
        let (_, out) = self.git.read(dir, args, &[])?;
        Ok(out
            .lines()
            .filter_map(|line| line.get(3..))
            .map(String::from)
            .collect())
    }

    pub(super) fn staged(&self, dir: &Path) -> Result<bool, Failed> {
        let (code, _) = self.git.read(
            dir,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--cached",
                "--quiet",
            ],
            &[1],
        )?;
        Ok(code == 1)
    }

    pub(super) fn unsaved(&self, dir: &Path) -> Result<bool, Failed> {
        let (code, _) = self.git.read(
            dir,
            &["diff", "--no-ext-diff", "--no-textconv", "--quiet"],
            &[1],
        )?;
        Ok(code == 1)
    }

    pub(super) fn clean(&self, dir: &Path) -> bool {
        self.git
            .ask(
                dir,
                &[
                    "--no-optional-locks",
                    "status",
                    "--porcelain",
                    "--untracked-files=no",
                ],
            )
            .is_some_and(|changes| changes.is_empty())
    }

    pub(super) fn tracks(&self, dir: &Path, name: &str) -> bool {
        let args = ["ls-files", "--error-unmatch", "--", name];
        self.git
            .run_env(dir, &args, &[("GIT_LITERAL_PATHSPECS", "1")])
            .is_ok()
    }

    pub(super) fn files(&self, dir: &Path, which: Files) -> Result<Vec<String>, Failed> {
        let args: &[&str] = match which {
            Files::Unmerged => &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--name-only",
                "--diff-filter=U",
            ],
            Files::Unsaved => &["diff", "--no-ext-diff", "--no-textconv", "--name-only"],
            Files::Staged => &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--cached",
                "--name-only",
            ],
            Files::Replayed => &[
                "diff-tree",
                "-r",
                "--name-only",
                "--no-commit-id",
                "REBASE_HEAD",
            ],
            Files::Changed => return self.changed_files(dir),
            Files::Deleted => {
                return self.git.names(
                    dir,
                    &[
                        "diff",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--name-only",
                        "--diff-filter=D",
                        "-z",
                    ],
                )
            }
            Files::Tracked => return self.tracked_files(dir),
        };
        self.git.lines(dir, args)
    }

    pub(super) fn changed(
        &self,
        dir: &Path,
        base: &str,
        head: &str,
    ) -> Result<Vec<String>, Failed> {
        self.git.names(
            dir,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--name-only",
                "--no-renames",
                "-z",
                "--end-of-options",
                base,
                head,
            ],
        )
    }

    pub(super) fn range_diff(
        &self,
        dir: &Path,
        old_base: &str,
        old_head: &str,
        new_base: &str,
        new_head: &str,
    ) -> Result<String, Failed> {
        let (old, new) = (
            format!("{old_base}..{old_head}"),
            format!("{new_base}..{new_head}"),
        );
        self.git.run(
            dir,
            &[
                "range-diff",
                "--no-color",
                "--creation-factor=100",
                &old,
                &new,
            ],
        )
    }

    pub(super) fn line_diff(
        &self,
        dir: &Path,
        old: &str,
        new: &str,
        path: &str,
    ) -> Result<String, Failed> {
        let args = [
            "diff",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--end-of-options",
            old,
            new,
            "--",
            path,
        ];
        self.git.run(dir, &args)
    }

    pub(super) fn diff_range(&self, dir: &Path, old: &str, new: &str) -> Result<String, Failed> {
        self.git.run(
            dir,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--end-of-options",
                &format!("{old}..{new}"),
            ],
        )
    }

    pub(super) fn diff_working(&self, dir: &Path, against: &str) -> Result<String, Failed> {
        self.git.run(
            dir,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--end-of-options",
                against,
            ],
        )
    }

    pub(super) fn path_diff(
        &self,
        dir: &Path,
        old: &str,
        new: &str,
        path: &str,
    ) -> Result<String, Failed> {
        let range = format!("{old}..{new}");
        let (_, out) = self.git.read(
            dir,
            &[
                "diff",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--end-of-options",
                &range,
                "--",
                path,
            ],
            &[],
        )?;
        Ok(out)
    }

    pub(super) fn diff_paths(
        &self,
        dir: &Path,
        old: &str,
        new: &str,
        paths: &[String],
    ) -> Result<String, Failed> {
        let mut args = vec![
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--end-of-options",
            old,
            new,
            "--",
        ];
        args.extend(paths.iter().map(String::as_str));
        self.git.read(dir, &args, &[]).map(|(_, out)| out)
    }

    pub(super) fn grep(
        &self,
        dir: &Path,
        rev: &str,
        pattern: &str,
        path: Option<&str>,
    ) -> Result<String, Failed> {
        reject_flag("git revision", rev)?;
        let mut args = vec![
            "grep",
            "-n",
            "-I",
            "-E",
            "--no-textconv",
            "-e",
            pattern,
            rev,
        ];
        if let Some(path) = path {
            args.extend(["--", path]);
        }
        let (_, out) = self.git.read(dir, &args, &[1])?;
        Ok(out)
    }

    pub(super) fn grep_at(
        &self,
        dir: &Path,
        words: &[String],
        rev: Option<&str>,
        paths: &[String],
    ) -> Result<(bool, String), Failed> {
        if let Some(rev) = rev {
            reject_flag("git revision", rev)?;
        }
        let mut args = vec!["grep", "-n", "-I", "-E", "--no-textconv"];
        if rev.is_none() {
            args.push("--no-index");
        }
        let mut split = words.len();
        let mut at = 0;
        while at < words.len() {
            let word = words[at].as_str();
            if word == "--" || !word.starts_with('-') {
                split = at;
                break;
            }
            if GREP_VALUED.contains(&word) && at + 1 < words.len() {
                at += 2;
            } else {
                at += 1;
            }
        }
        args.extend(words[..split].iter().map(String::as_str));
        let tail = words.get(split..).unwrap_or(&[]);
        let tail = if tail.first().is_some_and(|w| w == "--") {
            &tail[1..]
        } else {
            tail
        };
        for word in tail {
            args.extend(["-e", word.as_str()]);
        }
        if let Some(rev) = rev {
            args.push(rev);
        }
        args.push("--");
        args.extend(paths.iter().map(String::as_str));
        let (code, out) = self.git.read(dir, &args, &[1])?;
        Ok((code == 0, out))
    }

    pub(super) fn intent_to_add(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        self.git.lines(
            dir,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--name-only",
                "--diff-filter=A",
            ],
        )
    }

    pub(super) fn unstage_paths(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["rm", "--cached", "--quiet", "--"];
        args.extend(paths.iter().map(String::as_str));
        self.git.done(dir, &args)
    }

    pub(super) fn add_intent(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["add", "-N", "--"];
        args.extend(paths.iter().map(String::as_str));
        self.git.done(dir, &args)
    }

    pub(super) fn add_all(&self, dir: &Path) -> Result<(), Failed> {
        self.git.done(dir, &["add", "--all"])
    }

    pub(super) fn restore(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        let args: Vec<&str> = ["checkout", "HEAD", "--"]
            .into_iter()
            .chain(paths.iter().map(String::as_str))
            .collect();
        self.git
            .run_env(dir, &args, &[("GIT_LITERAL_PATHSPECS", "1")])
            .map(drop)
    }

    pub(super) fn reset_hard(&self, dir: &Path) -> Result<(), Failed> {
        self.git.done(dir, &["reset", "--hard", "--quiet"])
    }

    pub(super) fn reset_hard_to(&self, dir: &Path, rev: &str) -> Result<(), Failed> {
        reject_flag("git revision", rev)?;
        self.git.done(dir, &["reset", "--quiet", "--hard", rev])
    }

    pub(super) fn reset_keep(&self, dir: &Path, sha: &CommitSha) -> bool {
        self.git
            .holds(dir, &["reset", "--quiet", "--keep", sha.as_str()])
    }

    pub(super) fn remove_untracked(&self, dir: &Path) -> Result<(), Failed> {
        self.git.done(dir, &["clean", "--force", "-d", "--quiet"])
    }
}
