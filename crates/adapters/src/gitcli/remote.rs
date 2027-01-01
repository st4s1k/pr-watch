use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::httpsauth::HttpsAuth;
use super::{parse_sha, GitCli, CLEAR_ENV, SAFE_CONFIG};
use prw_core::git::Failed;
use prw_types::commitsha::CommitSha;
use prw_types::statedir::StateDir;

const REF_MOVED: &str = "cannot lock ref";
const FETCH_TRIES: usize = 3;
const FETCH: [&str; 6] = [
    "fetch",
    "--quiet",
    "--no-tags",
    "--no-recurse-submodules",
    "--refmap=",
    "--no-write-fetch-head",
];

pub(super) struct GitRemote<'a> {
    pub(super) git: &'a GitCli,
}

impl GitRemote<'_> {
    pub(super) fn clone_https(
        program: Option<&Path>,
        url: &str,
        target: &str,
        limit: Duration,
        state_dir: Option<&StateDir>,
    ) -> Result<(), Failed> {
        let span = tracing::info_span!(
            target: "spans",
            "git.call",
            what = "clone",
            ok = tracing::field::Empty,
            why = tracing::field::Empty
        )
        .entered();
        let result = Self::run_clone_https(program, url, target, limit, state_dir);
        span.record("ok", result.is_ok());
        if let Err(ref failed) = result {
            span.record("why", GitCli::git_why(failed));
        }
        result
    }

    fn run_clone_https(
        program: Option<&Path>,
        url: &str,
        target: &str,
        limit: Duration,
        state_dir: Option<&StateDir>,
    ) -> Result<(), Failed> {
        let program = match program {
            Some(path) => path.to_path_buf(),
            None => GitCli::locate().map_err(|why| Failed::Said(why.to_string()))?,
        };
        let auth = HttpsAuth::for_url(url, state_dir);
        let mut command = Command::new(program);
        command
            .args(SAFE_CONFIG)
            .args([
                "clone",
                "--quiet",
                "--no-checkout",
                "--end-of-options",
                url,
                target,
            ])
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
        auth.apply(&mut command);
        prw_core::process::run(command, "git", limit)
            .map(drop)
            .map_err(|failed| GitCli::classify(auth.scrub_failed(failed)))
    }

    fn fetched(&self, dir: &Path, remote: &str, args: &[&str]) -> Result<(), Failed> {
        let mut done = self.git.done_signed(dir, remote, args);
        for _ in 1..FETCH_TRIES {
            if !matches!(&done, Err(Failed::Said(why)) if why.contains(REF_MOVED)) {
                break;
            }
            done = self.git.done_signed(dir, remote, args);
        }
        done
    }

    pub(super) fn push_leased(
        &self,
        dir: &Path,
        branch: &str,
        read: &CommitSha,
    ) -> Result<(), Failed> {
        let target = format!("HEAD:refs/heads/{branch}");
        let lease = format!("--force-with-lease=refs/heads/{branch}:{read}");
        self.git.done_signed(
            dir,
            "origin",
            &[
                "push",
                "--quiet",
                "--recurse-submodules=no",
                &lease,
                "--end-of-options",
                "origin",
                &target,
            ],
        )
    }

    pub(super) fn push_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        let target = format!("{branch}:{branch}");
        self.git.done_signed(
            dir,
            "origin",
            &[
                "push",
                "--quiet",
                "--recurse-submodules=no",
                "-u",
                "--end-of-options",
                "origin",
                &target,
            ],
        )
    }

    pub(super) fn remote_head(
        &self,
        dir: &Path,
        branch: &str,
    ) -> Result<Option<CommitSha>, Failed> {
        let remote = format!("refs/heads/{branch}");
        let listed = self.git.run_signed(
            dir,
            "origin",
            &["ls-remote", "--end-of-options", "origin", &remote],
        )?;
        listed.split_whitespace().next().map(parse_sha).transpose()
    }

    pub(super) fn fetch(&self, dir: &Path, refs: &[String]) -> Result<(), Failed> {
        let args: Vec<&str> = [
            "fetch",
            "--quiet",
            "--no-recurse-submodules",
            "--end-of-options",
            "origin",
        ]
        .into_iter()
        .chain(refs.iter().map(String::as_str))
        .collect();
        self.fetched(dir, "origin", &args)
    }

    pub(super) fn fetch_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        let remote = format!("refs/heads/{branch}");
        self.fetched(
            dir,
            "origin",
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-recurse-submodules",
                "--end-of-options",
                "origin",
                &remote,
            ],
        )
    }

    pub(super) fn fetch_from(
        &self,
        dir: &Path,
        remote: &str,
        refs: &[String],
    ) -> Result<(), Failed> {
        let args: Vec<&str> = [
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-recurse-submodules",
            "--end-of-options",
            remote,
        ]
        .into_iter()
        .chain(refs.iter().map(String::as_str))
        .collect();
        self.fetched(dir, remote, &args)
    }

    pub(super) fn fetch_ref(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        let spec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
        let mut args = FETCH.to_vec();
        args.extend(["--end-of-options", "origin", &spec]);
        self.fetched(dir, "origin", &args)
    }

    pub(super) fn fetch_prune(&self, dir: &Path) -> Result<(), Failed> {
        self.fetched(
            dir,
            "origin",
            &[
                "fetch",
                "--quiet",
                "--prune",
                "--no-recurse-submodules",
                "origin",
            ],
        )
    }

    pub(super) fn origin_symrefs(&self, dir: &Path) -> Result<String, Failed> {
        self.git.run_signed(
            dir,
            "origin",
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

    pub(super) fn remotes(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        self.git.lines(dir, &["remote"])
    }

    pub(super) fn remote_url(&self, dir: &Path) -> Option<String> {
        self.git.run(dir, &["config", "remote.origin.url"]).ok()
    }

    pub(super) fn expanded_url(&self, dir: &Path) -> Option<String> {
        self.git.run(dir, &["remote", "get-url", "origin"]).ok()
    }

    pub(super) fn resolved_urls(&self, dir: &Path, remote: &str, is_push: bool) -> Vec<String> {
        if remote.is_empty() {
            return Vec::new();
        }
        if remote.contains("://") {
            return vec![remote.to_string()];
        }
        let args: &[&str] = if is_push {
            &["remote", "get-url", "--push", "--all", "--", remote]
        } else {
            &["remote", "get-url", "--all", "--", remote]
        };
        let listed = match self.git.run_scrubbed(dir, args) {
            Ok(out) => out,
            Err(_) if remote.starts_with('-') => return Vec::new(),
            Err(_) => {
                let key = format!("remote.{remote}.url");
                self.git
                    .run_scrubbed(dir, &["config", "--get", &key])
                    .unwrap_or_default()
            }
        };
        listed
            .lines()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(String::from)
            .collect()
    }
}
