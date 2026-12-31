use std::path::Path;

use super::{parse_sha, GitCli};
use prw_core::git::Failed;
use prw_types::commitsha::CommitSha;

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
        let args: Vec<&str> = ["fetch", "--quiet", "--end-of-options", "origin"]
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
        let args: Vec<&str> = ["fetch", "--quiet", "--no-tags", "--end-of-options", remote]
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
        self.fetched(dir, "origin", &["fetch", "--quiet", "--prune", "origin"])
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

    pub(super) fn resolved_url(&self, dir: &Path, remote: &str, is_push: bool) -> Option<String> {
        if remote.is_empty() {
            return None;
        }
        if remote.contains("://") {
            return Some(remote.to_string());
        }
        let args: &[&str] = if is_push {
            &["remote", "get-url", "--push", "--", remote]
        } else {
            &["remote", "get-url", "--", remote]
        };
        match self.git.run(dir, args) {
            Ok(url) if !url.is_empty() => Some(url),
            Ok(_) => None,
            Err(_) => {
                if remote.starts_with('-') {
                    return None;
                }
                let key = format!("remote.{remote}.url");
                match self.git.run(dir, &["config", "--get", &key]) {
                    Ok(url) if !url.is_empty() => Some(url),
                    Ok(_) | Err(_) => None,
                }
            }
        }
    }
}
