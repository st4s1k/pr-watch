use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use prw_core::filelock::FileLock;
use prw_core::git::{Aside, Failed, Files, Git, SetAside};
use prw_core::log::OrLog;
use prw_core::reach;
use prw_core::GitError;
use prw_types::commitsha::{BadCommitSha, CommitSha};

fn parse_sha(text: &str) -> Result<CommitSha, Failed> {
    text.parse()
        .map_err(|why: BadCommitSha| Failed::Said(why.to_string()))
}

fn unread(path: &Path, why: &std::io::Error) -> Failed {
    Failed::Said(format!("{} could not be read ({why})", path.display()))
}

fn gone_or_empty(dir: &Path) -> Result<bool, Failed> {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(true),
        Err(why) => Err(unread(dir, &why)),
    }
}

const PLACES: [&str; 4] = [
    "/opt/homebrew/bin/git",
    "/usr/local/bin/git",
    "/home/linuxbrew/.linuxbrew/bin/git",
    "C:\\Program Files\\Git\\cmd\\git.exe",
];

const LIMIT: Duration = Duration::from_secs(300);
const LOCAL_LIMIT: Duration = Duration::from_secs(60);

const NO_LAZY_FETCH: (&str, &str) = ("GIT_NO_LAZY_FETCH", "1");

const REBASE_STATES: [&str; 2] = ["rebase-merge", "rebase-apply"];

const NO_EDITOR: (&str, &str) = ("GIT_EDITOR", "true");

const REF_MOVED: &str = "cannot lock ref";

const FETCH_TRIES: usize = 3;

const CLEAR_ENV: [&str; 3] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"];

const SAFE_CONFIG: [&str; 6] = [
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "diff.external=",
];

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

const FETCH: [&str; 6] = [
    "fetch",
    "--quiet",
    "--no-tags",
    "--no-recurse-submodules",
    "--refmap=",
    "--no-write-fetch-head",
];

fn helper_value(program: &Path) -> String {
    let quoted = program.to_string_lossy().replace('\'', "'\\''");
    format!("!'{quoted}' git-credential")
}

fn signed_with(program: &Path, args: &[&str]) -> Vec<String> {
    [
        "-c".to_string(),
        "credential.helper=".to_string(),
        "-c".to_string(),
        format!("credential.helper={}", helper_value(program)),
    ]
    .into_iter()
    .chain(args.iter().copied().map(String::from))
    .collect()
}

fn signed(args: &[&str]) -> Vec<String> {
    let program = prw_core::session::start::program().unwrap_or_else(|_| PathBuf::from("prw"));
    signed_with(&program, args)
}

pub struct GitCli {
    program: PathBuf,
    local_limit: Duration,
}

impl GitCli {
    fn locate() -> Result<PathBuf, GitError> {
        which::which("git")
            .ok()
            .or_else(|| {
                PLACES
                    .iter()
                    .map(PathBuf::from)
                    .find(|place| place.is_file())
            })
            .ok_or(GitError::NoGit)
    }

    pub fn find() -> Result<GitCli, GitError> {
        Ok(GitCli {
            program: Self::locate()?,
            local_limit: LOCAL_LIMIT,
        })
    }

    fn remote_what(args: &[&str]) -> &'static str {
        match args.first().copied() {
            Some("fetch") => "fetch",
            Some("ls-remote") => "ls-remote",
            Some("push") => "push",
            _ => "remote",
        }
    }

    fn classify(failed: Failed) -> Failed {
        match failed {
            Failed::Said(why) => Failed::from_reach(reach::reach(&why), why),
            other => other,
        }
    }

    fn git_why(failed: &Failed) -> &'static str {
        match failed {
            Failed::TimedOut => "timeout",
            Failed::Halted(_) => "halted",
            Failed::Reach { .. } | Failed::Said(_) => "failed",
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) fn with_program(program: PathBuf, local_limit: Duration) -> GitCli {
        GitCli {
            program,
            local_limit,
        }
    }

    pub(crate) fn clone_https(url: &str, target: &str, limit: Duration) -> Result<(), Failed> {
        let span = tracing::info_span!(
            target: "spans",
            "git.call",
            what = "clone",
            ok = tracing::field::Empty,
            why = tracing::field::Empty
        )
        .entered();
        let result = Self::run_clone_https(url, target, limit);
        span.record("ok", result.is_ok());
        if let Err(ref failed) = result {
            span.record("why", Self::git_why(failed));
        }
        result
    }

    fn run_clone_https(url: &str, target: &str, limit: Duration) -> Result<(), Failed> {
        let program = Self::locate().map_err(|why| Failed::Said(why.to_string()))?;
        let args = signed(&[
            "clone",
            "--quiet",
            "--no-checkout",
            "--end-of-options",
            url,
            target,
        ]);
        let mut command = Command::new(program);
        command
            .args(SAFE_CONFIG)
            .args(&args)
            .env("GIT_TERMINAL_PROMPT", "0");
        let target_path = Path::new(target);
        if let Some(parent) = target_path
            .parent()
            .filter(|parent| target_path.is_absolute() && parent.is_dir())
        {
            command.current_dir(parent);
        }
        for name in CLEAR_ENV {
            command.env_remove(name);
        }
        prw_core::process::run(command, "git", limit)
            .map(drop)
            .map_err(Self::classify)
    }

    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(SAFE_CONFIG)
            .args(args)
            .current_dir(dir)
            .env("GIT_TERMINAL_PROMPT", "0");
        for name in CLEAR_ENV {
            command.env_remove(name);
        }
        command
    }

    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, Failed> {
        self.run_env(dir, args, &[])
    }

    fn run_env(&self, dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, Failed> {
        let mut command = self.command(dir, args);
        command.envs(env.iter().copied());
        prw_core::process::run(command, "git", LIMIT)
            .map(|reply| reply.out.trim().to_string())
            .map_err(Self::classify)
    }

    fn read(&self, dir: &Path, args: &[&str], also: &[i32]) -> Result<(i32, String), Failed> {
        let raw = prw_core::process::run_raw(self.command(dir, args), "git", self.local_limit)?;
        if raw.code == 0 || also.contains(&raw.code) {
            return Ok((raw.code, String::from_utf8_lossy(&raw.stdout).into_owned()));
        }
        let err = String::from_utf8_lossy(&raw.stderr);
        Err(Self::classify(Failed::Said(
            err.lines()
                .last()
                .unwrap_or("git failed")
                .trim()
                .to_string(),
        )))
    }

    fn run_signed(&self, dir: &Path, args: &[&str]) -> Result<String, Failed> {
        let span = tracing::info_span!(
            target: "spans",
            "git.call",
            what = Self::remote_what(args),
            ok = tracing::field::Empty,
            why = tracing::field::Empty
        )
        .entered();
        let owned = signed(args);
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let result = self.run(dir, &refs);
        span.record("ok", result.is_ok());
        if let Err(ref failed) = result {
            span.record("why", Self::git_why(failed));
        }
        result
    }

    fn done_signed(&self, dir: &Path, args: &[&str]) -> Result<(), Failed> {
        self.run_signed(dir, args).map(drop)
    }

    fn fetched(&self, dir: &Path, args: &[&str]) -> Result<(), Failed> {
        let mut done = self.done_signed(dir, args);
        for _ in 1..FETCH_TRIES {
            if !matches!(&done, Err(Failed::Said(why)) if why.contains(REF_MOVED)) {
                break;
            }
            done = self.done_signed(dir, args);
        }
        done
    }

    fn ask(&self, dir: &Path, args: &[&str]) -> Option<String> {
        self.run_env(dir, args, &[NO_LAZY_FETCH]).ok()
    }

    fn rebase_note(&self, dir: &Path, state: &str, note: &str) -> Result<Option<String>, Failed> {
        let name = format!("{state}/{note}");
        let args = ["rev-parse", "--git-path", &name];
        let path = dir.join(self.run_env(dir, &args, &[NO_LAZY_FETCH])?);
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text.trim().to_string())),
            Err(why) if why.kind() == ErrorKind::NotFound => Ok(None),
            Err(why) => Err(unread(&path, &why)),
        }
    }

    fn lines(&self, dir: &Path, args: &[&str]) -> Result<Vec<String>, Failed> {
        Ok(self.run(dir, args)?.lines().map(String::from).collect())
    }

    fn names(&self, dir: &Path, args: &[&str]) -> Result<Vec<String>, Failed> {
        let (_, out) = self.read(dir, args, &[])?;
        Ok(out
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect())
    }

    fn done(&self, dir: &Path, args: &[&str]) -> Result<(), Failed> {
        self.run(dir, args).map(drop)
    }

    fn holds(&self, dir: &Path, args: &[&str]) -> bool {
        self.run(dir, args).is_ok()
    }

    fn outside(&self, dir: &Path, refs: &[&str]) -> Result<bool, Failed> {
        let args = [&["rev-list", "-1", "HEAD", "--not"], refs].concat();
        let (_, out) = self.read(dir, &args, &[])?;
        Ok(!out.trim().is_empty())
    }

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
        let (_, out) = self.read(dir, args, &[])?;
        Ok(out
            .lines()
            .filter_map(|line| line.get(3..))
            .map(String::from)
            .collect())
    }

    fn stash_lock(&self, dir: &Path) -> Result<FileLock, Failed> {
        let common = self.run(dir, &["rev-parse", "--git-common-dir"])?;
        let common = Path::new(&common);
        let root = if common.is_absolute() {
            common.to_path_buf()
        } else {
            dir.join(common)
        };
        FileLock::wait(&root.join("pr-watch-stash.lock"))
            .map_err(|why| Failed::Said(why.to_string()))
    }

    fn stash_tip(&self, dir: &Path) -> Result<Option<CommitSha>, Failed> {
        let (code, out) = self.read(
            dir,
            &["rev-parse", "--verify", "--quiet", "refs/stash"],
            &[1],
        )?;
        if code == 1 {
            return Ok(None);
        }
        parse_sha(out.trim()).map(Some)
    }
}

impl Git for GitCli {
    fn head(&self, dir: &Path) -> Result<CommitSha, Failed> {
        self.run(dir, &["rev-parse", "HEAD"])
            .and_then(|sha| parse_sha(&sha))
    }

    fn resolve(&self, dir: &Path, name: &str) -> Option<CommitSha> {
        self.ask(
            dir,
            &["rev-parse", "--verify", "-q", "--end-of-options", name],
        )
        .filter(|sha| !sha.is_empty())
        .and_then(|sha| sha.parse().ok())
    }

    fn tree_of(&self, dir: &Path, commit: &str) -> Result<String, Failed> {
        self.run(
            dir,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{commit}^{{tree}}"),
            ],
        )
    }

    fn has_commit(&self, dir: &Path, sha: &CommitSha) -> bool {
        self.holds(
            dir,
            &[
                "cat-file",
                "-e",
                "--end-of-options",
                &format!("{sha}^{{commit}}"),
            ],
        )
    }

    fn missing(&self, dir: &Path, shas: &[CommitSha]) -> Result<Vec<CommitSha>, Failed> {
        if shas.is_empty() {
            return Ok(Vec::new());
        }
        let asked: String = shas
            .iter()
            .flat_map(|sha| [sha.as_str(), "^{commit}\n"])
            .collect();
        let said = prw_core::process::run_with_input(
            self.command(dir, &["cat-file", "--batch-check=%(objecttype)"]),
            "git",
            LIMIT,
            &asked,
        )
        .map_err(Self::classify)?;
        let kinds: Vec<&str> = said.out.lines().collect();
        Ok(shas
            .iter()
            .enumerate()
            .filter(|(at, _)| kinds.get(*at) != Some(&"commit"))
            .map(|(_, sha)| sha.clone())
            .collect())
    }

    fn is_ancestor(&self, dir: &Path, old: &str, new: &str) -> bool {
        self.holds(
            dir,
            &["merge-base", "--is-ancestor", "--end-of-options", old, new],
        )
    }

    fn merge_base(&self, dir: &Path, one: &str, two: &str) -> Result<CommitSha, Failed> {
        self.run(dir, &["merge-base", "--end-of-options", one, two])
            .and_then(|sha| parse_sha(&sha))
    }

    fn fork_point(&self, dir: &Path, branch: &str) -> Result<Option<CommitSha>, Failed> {
        let args = [
            "merge-base",
            "--fork-point",
            "--end-of-options",
            branch,
            "HEAD",
        ];
        let (code, out) = self.read(dir, &args, &[1])?;
        if code == 1 {
            return Ok(None);
        }
        parse_sha(out.trim()).map(Some)
    }

    fn staged(&self, dir: &Path) -> Result<bool, Failed> {
        let (code, _) = self.read(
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

    fn unsaved(&self, dir: &Path) -> Result<bool, Failed> {
        let (code, _) = self.read(
            dir,
            &["diff", "--no-ext-diff", "--no-textconv", "--quiet"],
            &[1],
        )?;
        Ok(code == 1)
    }

    fn clean(&self, dir: &Path) -> bool {
        self.ask(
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

    fn tracks(&self, dir: &Path, name: &str) -> bool {
        let args = ["ls-files", "--error-unmatch", "--", name];
        self.run_env(dir, &args, &[("GIT_LITERAL_PATHSPECS", "1")])
            .is_ok()
    }

    fn files(&self, dir: &Path, which: Files) -> Result<Vec<String>, Failed> {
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
                return self.names(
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
        self.lines(dir, args)
    }

    fn has_merge(&self, dir: &Path, base: &str, head: &str) -> Result<bool, Failed> {
        let range = format!("{base}..{head}");
        self.run(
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

    fn changed(&self, dir: &Path, base: &str, head: &str) -> Result<Vec<String>, Failed> {
        self.names(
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

    fn cherry(
        &self,
        dir: &Path,
        upstream: &str,
        head: &str,
        limit: &str,
    ) -> Result<Vec<String>, Failed> {
        Ok(self
            .lines(dir, &["cherry", "--end-of-options", upstream, head, limit])?
            .iter()
            .filter_map(|line| line.strip_prefix("+ ").map(String::from))
            .collect())
    }

    fn range_diff(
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
        self.run(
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

    fn line_diff(&self, dir: &Path, old: &str, new: &str, path: &str) -> Result<String, Failed> {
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
        self.run(dir, &args)
    }

    fn diff_range(&self, dir: &Path, old: &str, new: &str) -> Result<String, Failed> {
        self.run(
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

    fn diff_working(&self, dir: &Path, against: &str) -> Result<String, Failed> {
        self.run(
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

    fn path_diff(&self, dir: &Path, old: &str, new: &str, path: &str) -> Result<String, Failed> {
        let range = format!("{old}..{new}");
        let (_, out) = self.read(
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

    fn merge_tree(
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
        let (_, out) = self.read(dir, &args, &[1])?;
        let mut lines = out.lines();
        let tree = lines.next().unwrap_or_default().to_string();
        let files = lines
            .take_while(|line| !line.is_empty())
            .map(String::from)
            .collect();
        Ok((tree, files))
    }

    fn show(&self, dir: &Path, rev: &str, path: &str) -> Result<String, Failed> {
        let (_, out) = self.read(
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

    fn save(&self, dir: &Path, rev: &str, path: &str, file: &Path) -> Result<(), Failed> {
        let raw = prw_core::process::run_raw(
            self.command(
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
            self.local_limit,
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

    fn log(
        &self,
        dir: &Path,
        rev: &str,
        count: usize,
        path: Option<String>,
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
        if let Some(path) = &path {
            args.extend(["--", path]);
        }
        self.run(dir, &args)
    }

    fn grep(
        &self,
        dir: &Path,
        rev: &str,
        pattern: &str,
        path: Option<String>,
    ) -> Result<String, Failed> {
        let mut args = vec![
            "grep",
            "-n",
            "-I",
            "-E",
            "--no-textconv",
            "-e",
            pattern,
            "--end-of-options",
            rev,
        ];
        if let Some(path) = &path {
            args.extend(["--", path]);
        }
        let (_, out) = self.read(dir, &args, &[1])?;
        Ok(out)
    }

    fn commit_lines(&self, dir: &Path, base: &str, head: &str) -> Result<Vec<String>, Failed> {
        let range = format!("{base}..{head}");
        self.lines(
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

    fn commits_between(&self, dir: &Path, from: &str, to: &str) -> Result<Vec<CommitSha>, Failed> {
        let range = format!("{from}..{to}");
        self.lines(
            dir,
            &["rev-list", "--topo-order", "--end-of-options", &range],
        )?
        .iter()
        .map(|sha| parse_sha(sha))
        .collect()
    }

    fn count(&self, dir: &Path, from: &str, to: &str) -> Result<u32, Failed> {
        let range = format!("{from}..{to}");
        let said = self.run(dir, &["rev-list", "--count", "--end-of-options", &range])?;
        said.parse()
            .map_err(|_| Failed::Said(format!("git counted {said:?}")))
    }

    fn worktrees(&self, dir: &Path) -> Result<Vec<(PathBuf, Option<String>)>, Failed> {
        let listing = self.run_env(dir, &["worktree", "list", "--porcelain"], &[NO_LAZY_FETCH])?;
        let mut found: Vec<(PathBuf, Option<String>)> = Vec::new();
        let mut current: Option<(PathBuf, Option<String>)> = None;
        for line in listing.lines() {
            if let Some(place) = line.strip_prefix("worktree ") {
                if let Some(entry) = current.take() {
                    found.push(entry);
                }
                current = Some((place.into(), None));
            } else if let (Some(reference), Some((_, branch))) =
                (line.strip_prefix("branch "), current.as_mut())
            {
                *branch = Some(reference.to_string());
            } else if line == "bare" || line == "prunable" || line.starts_with("prunable ") {
                current = None;
            }
        }
        if let Some(entry) = current {
            found.push(entry);
        }
        Ok(found)
    }

    fn rebasing(&self, dir: &Path) -> bool {
        self.rebase_open(dir).unwrap_or(false)
    }

    fn rebase_open(&self, dir: &Path) -> Result<bool, Failed> {
        for name in REBASE_STATES {
            let path = self.run(dir, &["rev-parse", "--git-path", name])?;
            if dir.join(path).exists() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn rebasing_from(&self, dir: &Path) -> Option<String> {
        REBASE_STATES
            .iter()
            .find_map(|state| self.rebase_note(dir, state, "orig-head").ok().flatten())
    }

    fn rebasing_branches(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        if gone_or_empty(dir)? {
            return Ok(Vec::new());
        }
        for state in REBASE_STATES {
            if let Some(started_on) = self.rebase_note(dir, state, "head-name")? {
                let carried = self.rebase_note(dir, state, "update-refs")?;
                return Ok(started_on
                    .lines()
                    .chain(carried.iter().flat_map(|refs| refs.lines()))
                    .filter(|line| line.starts_with("refs/heads/"))
                    .map(String::from)
                    .collect());
            }
        }
        Ok(Vec::new())
    }

    fn merges(&self, dir: &Path, base: &str, head: &str) -> Result<bool, GitError> {
        let raw = prw_core::process::run_raw(
            self.command(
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
            self.local_limit,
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

    fn default_branch(&self, dir: &Path) -> String {
        self.run(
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

    fn amend(&self, dir: &Path, message: Option<String>) -> Result<(), Failed> {
        match message {
            Some(text) => self.done(dir, &["commit", "--amend", "--quiet", "-m", &text]),
            None => self.done(dir, &["commit", "--amend", "--no-edit", "--quiet"]),
        }
    }

    fn message(&self, dir: &Path, rev: &str) -> Result<String, Failed> {
        self.run(dir, &["log", "-1", "--format=%B", "--end-of-options", rev])
    }

    fn push_leased(&self, dir: &Path, branch: &str, read: &CommitSha) -> Result<(), Failed> {
        let target = format!("HEAD:refs/heads/{branch}");
        let lease = format!("--force-with-lease=refs/heads/{branch}:{read}");
        self.done_signed(
            dir,
            &[
                "push",
                "--quiet",
                &lease,
                "--end-of-options",
                "origin",
                &target,
            ],
        )
    }

    fn remote_head(&self, dir: &Path, branch: &str) -> Result<Option<CommitSha>, Failed> {
        let remote = format!("refs/heads/{branch}");
        let listed = self.run_signed(dir, &["ls-remote", "--end-of-options", "origin", &remote])?;
        listed.split_whitespace().next().map(parse_sha).transpose()
    }

    fn fetch(&self, dir: &Path, refs: &[String]) -> Result<(), Failed> {
        let args: Vec<&str> = ["fetch", "--quiet", "--end-of-options", "origin"]
            .into_iter()
            .chain(refs.iter().map(String::as_str))
            .collect();
        self.fetched(dir, &args)
    }

    fn fetch_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        let remote = format!("refs/heads/{branch}");
        self.fetched(
            dir,
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "--end-of-options",
                "origin",
                &remote,
            ],
        )
    }

    fn reset_keep(&self, dir: &Path, sha: &CommitSha) -> bool {
        self.holds(dir, &["reset", "--quiet", "--keep", sha.as_str()])
    }

    fn move_branch(&self, dir: &Path, branch: &str, new: &CommitSha, old: &CommitSha) -> bool {
        let reference = format!("refs/heads/{branch}");
        self.holds(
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

    fn write_tree(&self, dir: &Path) -> Result<String, Failed> {
        self.run(dir, &["write-tree"])
    }

    fn rebase_abort(&self, dir: &Path) -> Result<(), Failed> {
        self.done(dir, &["rebase", "--abort"])
    }

    fn rebase_onto(&self, dir: &Path, upstream: &str, since: Option<String>) -> Result<(), Failed> {
        let mut args = vec![
            "-c",
            "rerere.enabled=true",
            "-c",
            "rerere.autoupdate=true",
            "rebase",
            "--quiet",
        ];
        match &since {
            Some(since) => args.extend(["--onto", upstream, since]),
            None => args.push(upstream),
        }
        self.run_env(dir, &args, &[NO_EDITOR]).map(drop)
    }

    fn rebase_continue(&self, dir: &Path) -> Result<(), Failed> {
        self.run_env(dir, &["rebase", "--continue"], &[NO_EDITOR])
            .map(drop)
    }

    fn detach(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.done(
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

    fn force_detach(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.done(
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

    fn add_worktree(&self, dir: &Path, at: &Path, target: &str) -> Result<(), Failed> {
        let at = at.to_string_lossy();
        self.done(
            dir,
            &[
                "worktree",
                "add",
                "--quiet",
                "--detach",
                "--end-of-options",
                &at,
                target,
            ],
        )
    }

    fn remove_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed> {
        let at = at.to_string_lossy();
        self.done(dir, &["worktree", "remove", "--force", &at])
    }

    fn drop_clean_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed> {
        let at = at.to_string_lossy();
        self.done(dir, &["worktree", "remove", &at])
    }

    fn unpushed(&self, dir: &Path) -> Result<bool, Failed> {
        self.outside(dir, &["--remotes"])
    }

    fn unbranched(&self, dir: &Path) -> Result<bool, Failed> {
        self.outside(dir, &["--branches", "--remotes"])
    }

    fn merge_file(&self, mine: &Path, base: &Path, new: &Path) -> Result<String, Failed> {
        let args = [
            "merge-file",
            "-p",
            &mine.to_string_lossy(),
            &base.to_string_lossy(),
            &new.to_string_lossy(),
        ];
        let dir = mine.parent().unwrap_or(Path::new("."));
        self.read(dir, &args, &[]).map(|(_, merged)| merged)
    }

    fn prune_worktrees(&self, dir: &Path) {
        if let Err(why) = self.run(dir, &["worktree", "prune"]) {
            tracing::warn!(dir = %dir.display(), %why, "git worktree prune failed");
        }
    }

    fn repair_worktrees(&self, dir: &Path) -> Result<(), Failed> {
        self.done(dir, &["worktree", "repair"])
    }

    fn set_aside(&self, dir: &Path, what: SetAside) -> Result<Option<Aside>, Failed> {
        let _lock = self.stash_lock(dir)?;
        let before = self.stash_tip(dir)?;
        match what {
            SetAside::All => {
                self.done(dir, &["stash", "push", "--quiet", "--include-untracked"])?;
            }
            SetAside::Named(name) => self.done(
                dir,
                &[
                    "stash",
                    "push",
                    "--quiet",
                    "--include-untracked",
                    "-m",
                    &name,
                ],
            )?,
            SetAside::Tracked => self.done(dir, &["stash", "push", "--quiet"])?,
        }
        let after = self.stash_tip(dir)?;
        Ok(after
            .filter(|sha| before.as_ref() != Some(sha))
            .map(Aside::new))
    }

    fn bring_back(&self, dir: &Path, aside: &Aside, with_index: bool) -> Result<(), Failed> {
        if with_index {
            self.done(
                dir,
                &["stash", "apply", "--quiet", "--index", aside.as_str()],
            )?;
        } else {
            self.done(dir, &["stash", "apply", "--quiet", aside.as_str()])?;
        }
        self.drop_stash(dir, aside).or_log("stash drop");
        Ok(())
    }

    fn stashes(&self, dir: &Path) -> Result<Vec<(Aside, String)>, Failed> {
        Ok(self
            .lines(dir, &["stash", "list", "--format=%H\t%gs"])?
            .iter()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(sha, subject)| Some((Aside::new(sha.parse().ok()?), subject.to_string())))
            .collect())
    }

    fn drop_stash(&self, dir: &Path, aside: &Aside) -> Result<(), Failed> {
        let _lock = self.stash_lock(dir)?;
        let slot = self
            .lines(dir, &["stash", "list", "--format=%gd\t%H"])?
            .into_iter()
            .find_map(|line| {
                let (name, sha) = line.split_once('\t')?;
                (sha == aside.as_str()).then(|| name.to_string())
            });
        if let Some(slot) = slot {
            self.done(dir, &["stash", "drop", "--quiet", &slot])?;
        }
        Ok(())
    }

    fn reset_hard(&self, dir: &Path) -> Result<(), Failed> {
        self.done(dir, &["reset", "--hard", "--quiet"])
    }

    fn remove_untracked(&self, dir: &Path) -> Result<(), Failed> {
        self.done(dir, &["clean", "--force", "-d", "--quiet"])
    }

    fn add_all(&self, dir: &Path) -> Result<(), Failed> {
        self.done(dir, &["add", "--all"])
    }

    fn top_level(&self, dir: &Path) -> Option<PathBuf> {
        self.run(dir, &["rev-parse", "--show-toplevel"])
            .ok()
            .map(PathBuf::from)
    }

    fn current_branch(&self, dir: &Path) -> Option<String> {
        self.run(dir, &["symbolic-ref", "--short", "-q", "HEAD"])
            .ok()
            .filter(|branch| !branch.is_empty())
    }

    fn remote_url(&self, dir: &Path) -> Option<String> {
        self.run(dir, &["config", "remote.origin.url"]).ok()
    }

    fn expanded_url(&self, dir: &Path) -> Option<String> {
        self.run(dir, &["remote", "get-url", "origin"]).ok()
    }

    fn newest_tag(&self, dir: &Path) -> Option<String> {
        self.run(
            dir,
            &["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"],
        )
        .ok()
    }

    fn tags_merged(&self, dir: &Path, into: &str) -> Result<Vec<String>, Failed> {
        self.lines(dir, &["tag", "--list", "v*", "--merged", into])
    }

    fn remotes(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        self.lines(dir, &["remote"])
    }

    fn upstream_branch(&self, dir: &Path) -> Result<String, Failed> {
        self.run(
            dir,
            &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
        )
    }

    fn head_remote(&self, dir: &Path) -> Option<String> {
        let current = self
            .run(dir, &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_default();
        self.run(dir, &["config", &format!("branch.{current}.remote")])
            .ok()
            .filter(|remote| !remote.is_empty())
    }

    fn fetch_from(&self, dir: &Path, remote: &str, refs: &[String]) -> Result<(), Failed> {
        let args: Vec<&str> = ["fetch", "--quiet", "--no-tags", "--end-of-options", remote]
            .into_iter()
            .chain(refs.iter().map(String::as_str))
            .collect();
        self.fetched(dir, &args)
    }

    fn titles(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
        most: usize,
    ) -> Result<Vec<(String, String)>, Failed> {
        let most = format!("--max-count={most}");
        let range = format!("{from}..{to}");
        Ok(self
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

    fn merge_ff(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.done(
            dir,
            &["merge", "--ff-only", "--quiet", "--end-of-options", target],
        )
    }

    fn restore(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        let args: Vec<&str> = ["checkout", "HEAD", "--"]
            .into_iter()
            .chain(paths.iter().map(String::as_str))
            .collect();
        self.run_env(dir, &args, &[("GIT_LITERAL_PATHSPECS", "1")])
            .map(drop)
    }

    fn prefix(&self, dir: &Path) -> Result<String, Failed> {
        self.run(dir, &["rev-parse", "--show-prefix"])
    }

    fn origin_symrefs(&self, dir: &Path) -> Result<String, Failed> {
        self.run_signed(
            dir,
            &[
                "ls-remote",
                "--symref",
                "origin",
                "HEAD",
                "refs/heads/main",
                "refs/heads/master",
            ],
        )
    }

    fn fetch_ref(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        let spec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
        let mut args = FETCH.to_vec();
        args.extend(["--end-of-options", "origin", &spec]);
        self.fetched(dir, &args)
    }

    fn ls_tree(&self, dir: &Path, tree: &str) -> Result<Vec<(String, bool)>, Failed> {
        let (_, out) = self.read(dir, &["ls-tree", "-z", "--end-of-options", tree], &[])?;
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

    fn diff_paths(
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
        self.read(dir, &args, &[]).map(|(_, out)| out)
    }

    fn grep_at(
        &self,
        dir: &Path,
        words: &[String],
        rev: Option<String>,
        paths: &[String],
    ) -> Result<(bool, String), Failed> {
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
        args.push("--end-of-options");
        let tail = words.get(split..).unwrap_or(&[]);
        let tail = if tail.first().is_some_and(|w| w == "--") {
            &tail[1..]
        } else {
            tail
        };
        args.extend(tail.iter().map(String::as_str));
        if let Some(rev) = rev.as_deref() {
            args.push(rev);
        }
        args.push("--");
        args.extend(paths.iter().map(String::as_str));
        let (code, out) = self.read(dir, &args, &[1])?;
        Ok((code == 0, out))
    }

    fn object_kind(&self, dir: &Path, object: &str) -> Result<String, Failed> {
        let (_, out) = self.read(dir, &["cat-file", "-t", "--end-of-options", object], &[])?;
        Ok(out.trim().to_string())
    }

    fn fetch_prune(&self, dir: &Path) -> Result<(), Failed> {
        self.fetched(dir, &["fetch", "--quiet", "--prune", "origin"])
    }

    fn checkout_branch(&self, dir: &Path, branch: &str, target: &str) -> Result<(), Failed> {
        self.done(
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

    fn commit_file(&self, dir: &Path, message: &Path) -> Result<(), Failed> {
        let message = message.to_string_lossy();
        self.done(dir, &["commit", "--quiet", "-F", &message])
    }

    fn push_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        let target = format!("{branch}:{branch}");
        self.done_signed(
            dir,
            &[
                "push",
                "--quiet",
                "-u",
                "--end-of-options",
                "origin",
                &target,
            ],
        )
    }

    fn intent_to_add(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        self.lines(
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

    fn unstage_paths(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["rm", "--cached", "--quiet", "--"];
        args.extend(paths.iter().map(String::as_str));
        self.done(dir, &args)
    }

    fn add_intent(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["add", "-N", "--"];
        args.extend(paths.iter().map(String::as_str));
        self.done(dir, &args)
    }

    fn short_sha(&self, dir: &Path, rev: &str) -> Result<CommitSha, Failed> {
        self.run(dir, &["rev-parse", "--short", "--end-of-options", rev])
            .and_then(|sha| parse_sha(&sha))
    }

    fn reset_hard_to(&self, dir: &Path, rev: &str) -> Result<(), Failed> {
        self.done(
            dir,
            &["reset", "--quiet", "--hard", "--end-of-options", rev],
        )
    }

    fn cherry_ahead(&self, dir: &Path, upstream: &str) -> Result<bool, Failed> {
        Ok(self
            .lines(dir, &["cherry", "--end-of-options", upstream, "HEAD"])?
            .iter()
            .any(|line| line.starts_with('+')))
    }
}

#[cfg(test)]
#[path = "tests/gitcli.rs"]
mod tests;
