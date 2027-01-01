use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use prw_core::git::{Aside, Failed, Files, Git, SetAside};
use prw_core::reach;
use prw_core::GitError;
use prw_types::commitsha::{BadCommitSha, CommitSha};
use prw_types::statedir::StateDir;

mod diff;
mod history;
mod httpsauth;
mod rebase;
mod remote;
mod stash;
mod tree;
mod worktree;

use diff::GitDiff;
use history::GitHistory;
use httpsauth::HttpsAuth;
use rebase::GitRebase;
use remote::GitRemote;
use stash::GitStash;
use tree::GitTree;
use worktree::GitWorktree;

pub(super) fn parse_sha(text: &str) -> Result<CommitSha, Failed> {
    text.parse()
        .map_err(|why: BadCommitSha| Failed::Said(why.to_string()))
}

pub(super) fn reject_flag(what: &str, value: &str) -> Result<(), Failed> {
    if value.starts_with('-') {
        return Err(Failed::Said(format!("invalid {what}: {value}")));
    }
    Ok(())
}

const PLACES: [&str; 5] = [
    "/opt/homebrew/bin/git",
    "/usr/local/bin/git",
    "/usr/bin/git",
    "/home/linuxbrew/.linuxbrew/bin/git",
    "C:\\Program Files\\Git\\cmd\\git.exe",
];

pub(super) const LIMIT: Duration = Duration::from_secs(300);
const LOCAL_LIMIT: Duration = Duration::from_secs(60);

pub(super) const NO_LAZY_FETCH: (&str, &str) = ("GIT_NO_LAZY_FETCH", "1");

pub(super) const CLEAR_ENV: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
];

pub(super) const SAFE_CONFIG: [&str; 8] = [
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "diff.external=",
    "-c",
    "protocol.ext.allow=never",
];

pub struct GitCli {
    program: PathBuf,
    pub(super) local_limit: Duration,
    state_dir: Option<StateDir>,
}

impl GitCli {
    fn locate_fixed() -> Option<PathBuf> {
        PLACES
            .iter()
            .map(PathBuf::from)
            .find(|place| place.is_file())
    }

    pub(super) fn locate() -> Result<PathBuf, GitError> {
        if prw_core::session::env::in_agent_session() {
            return Self::locate_fixed().ok_or(GitError::NoGit);
        }
        which::which("git")
            .ok()
            .or_else(Self::locate_fixed)
            .ok_or(GitError::NoGit)
    }

    pub fn find() -> Result<GitCli, GitError> {
        Ok(GitCli {
            program: Self::locate()?,
            local_limit: LOCAL_LIMIT,
            state_dir: None,
        })
    }

    pub fn in_dir(state_dir: &StateDir) -> Result<GitCli, GitError> {
        Ok(GitCli {
            program: Self::locate()?,
            local_limit: LOCAL_LIMIT,
            state_dir: Some(state_dir.clone()),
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

    pub(super) fn classify(failed: Failed) -> Failed {
        match failed {
            Failed::Said(why) => Failed::from_reach(reach::reach(&why), why),
            other => other,
        }
    }

    pub(super) fn git_why(failed: &Failed) -> &'static str {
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
            state_dir: None,
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) fn with_state_dir(mut self, state_dir: StateDir) -> GitCli {
        self.state_dir = Some(state_dir);
        self
    }

    #[cfg(all(test, unix))]
    pub(crate) fn clone_https_with(
        program: &Path,
        url: &str,
        target: &str,
        limit: Duration,
        state_dir: Option<&StateDir>,
    ) -> Result<(), Failed> {
        GitRemote::clone_https(Some(program), url, target, limit, state_dir)
    }

    pub(crate) fn clone_https(
        url: &str,
        target: &str,
        limit: Duration,
        state_dir: Option<&StateDir>,
    ) -> Result<(), Failed> {
        GitRemote::clone_https(None, url, target, limit, state_dir)
    }

    pub(super) fn command(&self, dir: &Path, args: &[&str]) -> Command {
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

    pub(super) fn run(&self, dir: &Path, args: &[&str]) -> Result<String, Failed> {
        self.run_env(dir, args, &[])
    }

    pub(super) fn run_scrubbed(&self, dir: &Path, args: &[&str]) -> Result<String, Failed> {
        let mut command = self.command(dir, args);
        HttpsAuth::scrub_env(&mut command);
        Self::run_output(command)
    }

    fn run_output(command: Command) -> Result<String, Failed> {
        prw_core::process::run(command, "git", LIMIT)
            .map(|reply| reply.out.trim().to_string())
            .map_err(Self::classify)
    }

    pub(super) fn run_env(
        &self,
        dir: &Path,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Result<String, Failed> {
        let mut command = self.command(dir, args);
        command.envs(env.iter().copied());
        Self::run_output(command)
    }

    pub(super) fn read(
        &self,
        dir: &Path,
        args: &[&str],
        also: &[i32],
    ) -> Result<(i32, String), Failed> {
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

    fn local_ssl_override(&self, dir: &Path, refuse_proxy: bool) -> Result<Option<String>, Failed> {
        let mut command = self.command(dir, &["config", "--list", "--name-only", "-z"]);
        HttpsAuth::scrub_env_local_only(&mut command);
        let raw = prw_core::process::run_raw(command, "git", self.local_limit)?;
        if raw.code != 0 {
            let err = String::from_utf8_lossy(&raw.stderr);
            return Err(Self::classify(Failed::Said(
                err.lines()
                    .last()
                    .unwrap_or("git failed")
                    .trim()
                    .to_string(),
            )));
        }
        let stdout = String::from_utf8_lossy(&raw.stdout);
        Ok(stdout
            .split('\0')
            .filter(|key| !key.is_empty())
            .find(|key| {
                HttpsAuth::is_blocked_ssl_config_key(key)
                    || (refuse_proxy && HttpsAuth::is_blocked_proxy_config_key(key))
            })
            .map(String::from))
    }

    fn exec_signed(&self, dir: &Path, remote: &str, args: &[&str]) -> Result<String, Failed> {
        let is_push = args.first().copied() == Some("push");
        let urls = self.remote().resolved_urls(dir, remote, is_push);
        let in_agent = prw_core::session::env::in_agent_session();
        let managed = HttpsAuth::in_managed_checkout(self.state_dir.as_ref(), dir);
        if (in_agent || managed)
            && urls
                .first()
                .is_some_and(|url| HttpsAuth::https_authority(url).is_some())
        {
            if let Some(key) = self.local_ssl_override(dir, managed)? {
                return Err(Failed::Said(format!(
                    "refused repo-local git TLS override `{key}` in agent session or managed checkout"
                )));
            }
        }
        let auth = HttpsAuth::for_urls(&urls, self.state_dir.as_ref())?.with_remote(remote);
        let mut command = self.command(dir, args);
        auth.apply(&mut command);
        prw_core::process::run(command, "git", LIMIT)
            .map(|reply| auth.scrub(reply.out.trim()))
            .map_err(|failed| Self::classify(auth.scrub_failed(failed)))
    }

    pub(super) fn run_signed(
        &self,
        dir: &Path,
        remote: &str,
        args: &[&str],
    ) -> Result<String, Failed> {
        let span = tracing::info_span!(
            target: "spans",
            "git.call",
            what = Self::remote_what(args),
            ok = tracing::field::Empty,
            why = tracing::field::Empty
        )
        .entered();
        let result = self.exec_signed(dir, remote, args);
        span.record("ok", result.is_ok());
        if let Err(ref failed) = result {
            span.record("why", Self::git_why(failed));
        }
        result
    }

    pub(super) fn done_signed(
        &self,
        dir: &Path,
        remote: &str,
        args: &[&str],
    ) -> Result<(), Failed> {
        self.run_signed(dir, remote, args).map(drop)
    }

    pub(super) fn ask(&self, dir: &Path, args: &[&str]) -> Option<String> {
        self.run_env(dir, args, &[NO_LAZY_FETCH]).ok()
    }

    pub(super) fn lines(&self, dir: &Path, args: &[&str]) -> Result<Vec<String>, Failed> {
        Ok(self.run(dir, args)?.lines().map(String::from).collect())
    }

    pub(super) fn names(&self, dir: &Path, args: &[&str]) -> Result<Vec<String>, Failed> {
        let (_, out) = self.read(dir, args, &[])?;
        Ok(out
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect())
    }

    pub(super) fn done(&self, dir: &Path, args: &[&str]) -> Result<(), Failed> {
        self.run(dir, args).map(drop)
    }

    pub(super) fn holds(&self, dir: &Path, args: &[&str]) -> bool {
        self.run(dir, args).is_ok()
    }

    fn diff(&self) -> GitDiff<'_> {
        GitDiff { git: self }
    }

    fn history(&self) -> GitHistory<'_> {
        GitHistory { git: self }
    }

    fn tree(&self) -> GitTree<'_> {
        GitTree { git: self }
    }

    fn remote(&self) -> GitRemote<'_> {
        GitRemote { git: self }
    }

    fn rebase(&self) -> GitRebase<'_> {
        GitRebase { git: self }
    }

    fn stash(&self) -> GitStash<'_> {
        GitStash { git: self }
    }

    fn worktree(&self) -> GitWorktree<'_> {
        GitWorktree { git: self }
    }
}

impl Git for GitCli {
    fn head(&self, dir: &Path) -> Result<CommitSha, Failed> {
        self.history().head(dir)
    }

    fn resolve(&self, dir: &Path, name: &str) -> Option<CommitSha> {
        self.history().resolve(dir, name)
    }

    fn tree_of(&self, dir: &Path, commit: &str) -> Result<String, Failed> {
        self.tree().tree_of(dir, commit)
    }

    fn has_commit(&self, dir: &Path, sha: &CommitSha) -> bool {
        self.history().has_commit(dir, sha)
    }

    fn missing(&self, dir: &Path, shas: &[CommitSha]) -> Result<Vec<CommitSha>, Failed> {
        self.history().missing(dir, shas)
    }

    fn is_ancestor(&self, dir: &Path, old: &str, new: &str) -> bool {
        self.history().is_ancestor(dir, old, new)
    }

    fn merge_base(&self, dir: &Path, one: &str, two: &str) -> Result<CommitSha, Failed> {
        self.history().merge_base(dir, one, two)
    }

    fn fork_point(&self, dir: &Path, branch: &str) -> Result<Option<CommitSha>, Failed> {
        self.history().fork_point(dir, branch)
    }

    fn staged(&self, dir: &Path) -> Result<bool, Failed> {
        self.diff().staged(dir)
    }

    fn unsaved(&self, dir: &Path) -> Result<bool, Failed> {
        self.diff().unsaved(dir)
    }

    fn clean(&self, dir: &Path) -> bool {
        self.diff().clean(dir)
    }

    fn tracks(&self, dir: &Path, name: &str) -> bool {
        self.diff().tracks(dir, name)
    }

    fn files(&self, dir: &Path, which: Files) -> Result<Vec<String>, Failed> {
        self.diff().files(dir, which)
    }

    fn has_merge(&self, dir: &Path, base: &str, head: &str) -> Result<bool, Failed> {
        self.history().has_merge(dir, base, head)
    }

    fn changed(&self, dir: &Path, base: &str, head: &str) -> Result<Vec<String>, Failed> {
        self.diff().changed(dir, base, head)
    }

    fn cherry(
        &self,
        dir: &Path,
        upstream: &str,
        head: &str,
        limit: &str,
    ) -> Result<Vec<String>, Failed> {
        self.history().cherry(dir, upstream, head, limit)
    }

    fn range_diff(
        &self,
        dir: &Path,
        old_base: &str,
        old_head: &str,
        new_base: &str,
        new_head: &str,
    ) -> Result<String, Failed> {
        self.diff()
            .range_diff(dir, old_base, old_head, new_base, new_head)
    }

    fn line_diff(&self, dir: &Path, old: &str, new: &str, path: &str) -> Result<String, Failed> {
        self.diff().line_diff(dir, old, new, path)
    }

    fn diff_range(&self, dir: &Path, old: &str, new: &str) -> Result<String, Failed> {
        self.diff().diff_range(dir, old, new)
    }

    fn diff_working(&self, dir: &Path, against: &str) -> Result<String, Failed> {
        self.diff().diff_working(dir, against)
    }

    fn path_diff(&self, dir: &Path, old: &str, new: &str, path: &str) -> Result<String, Failed> {
        self.diff().path_diff(dir, old, new, path)
    }

    fn merge_tree(
        &self,
        dir: &Path,
        ours: &str,
        theirs: &str,
    ) -> Result<(String, Vec<String>), Failed> {
        self.tree().merge_tree(dir, ours, theirs)
    }

    fn show(&self, dir: &Path, rev: &str, path: &str) -> Result<String, Failed> {
        self.tree().show(dir, rev, path)
    }

    fn save(&self, dir: &Path, rev: &str, path: &str, file: &Path) -> Result<(), Failed> {
        self.tree().save(dir, rev, path, file)
    }

    fn log(
        &self,
        dir: &Path,
        rev: &str,
        count: usize,
        path: Option<String>,
    ) -> Result<String, Failed> {
        self.history().log(dir, rev, count, path.as_deref())
    }

    fn grep(
        &self,
        dir: &Path,
        rev: &str,
        pattern: &str,
        path: Option<String>,
    ) -> Result<String, Failed> {
        self.diff().grep(dir, rev, pattern, path.as_deref())
    }

    fn commit_lines(&self, dir: &Path, base: &str, head: &str) -> Result<Vec<String>, Failed> {
        self.history().commit_lines(dir, base, head)
    }

    fn commits_between(&self, dir: &Path, from: &str, to: &str) -> Result<Vec<CommitSha>, Failed> {
        self.history().commits_between(dir, from, to)
    }

    fn count(&self, dir: &Path, from: &str, to: &str) -> Result<u32, Failed> {
        self.history().count(dir, from, to)
    }

    fn worktrees(&self, dir: &Path) -> Result<Vec<(PathBuf, Option<String>)>, Failed> {
        self.worktree().worktrees(dir)
    }

    fn rebasing(&self, dir: &Path) -> bool {
        self.rebase().rebasing(dir)
    }

    fn rebase_open(&self, dir: &Path) -> Result<bool, Failed> {
        self.rebase().rebase_open(dir)
    }

    fn rebasing_from(&self, dir: &Path) -> Option<String> {
        self.rebase().rebasing_from(dir)
    }

    fn rebasing_branches(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        self.rebase().rebasing_branches(dir)
    }

    fn merges(&self, dir: &Path, base: &str, head: &str) -> Result<bool, GitError> {
        self.tree().merges(dir, base, head)
    }

    fn default_branch(&self, dir: &Path) -> String {
        self.history().default_branch(dir)
    }

    fn amend(&self, dir: &Path, message: Option<String>) -> Result<(), Failed> {
        self.history().amend(dir, message)
    }

    fn message(&self, dir: &Path, rev: &str) -> Result<String, Failed> {
        self.history().message(dir, rev)
    }

    fn push_leased(&self, dir: &Path, branch: &str, read: &CommitSha) -> Result<(), Failed> {
        self.remote().push_leased(dir, branch, read)
    }

    fn remote_head(&self, dir: &Path, branch: &str) -> Result<Option<CommitSha>, Failed> {
        self.remote().remote_head(dir, branch)
    }

    fn fetch(&self, dir: &Path, refs: &[String]) -> Result<(), Failed> {
        self.remote().fetch(dir, refs)
    }

    fn fetch_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        self.remote().fetch_branch(dir, branch)
    }

    fn reset_keep(&self, dir: &Path, sha: &CommitSha) -> bool {
        self.diff().reset_keep(dir, sha)
    }

    fn move_branch(&self, dir: &Path, branch: &str, new: &CommitSha, old: &CommitSha) -> bool {
        self.history().move_branch(dir, branch, new, old)
    }

    fn write_tree(&self, dir: &Path) -> Result<String, Failed> {
        self.tree().write_tree(dir)
    }

    fn rebase_abort(&self, dir: &Path) -> Result<(), Failed> {
        self.rebase().rebase_abort(dir)
    }

    fn rebase_onto(&self, dir: &Path, upstream: &str, since: Option<String>) -> Result<(), Failed> {
        self.rebase().rebase_onto(dir, upstream, since.as_deref())
    }

    fn rebase_continue(&self, dir: &Path) -> Result<(), Failed> {
        self.rebase().rebase_continue(dir)
    }

    fn detach(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.history().detach(dir, target)
    }

    fn force_detach(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.history().force_detach(dir, target)
    }

    fn add_worktree(&self, dir: &Path, at: &Path, target: &str) -> Result<(), Failed> {
        self.worktree().add_worktree(dir, at, target)
    }

    fn remove_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed> {
        self.worktree().remove_worktree(dir, at)
    }

    fn drop_clean_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed> {
        self.worktree().drop_clean_worktree(dir, at)
    }

    fn unpushed(&self, dir: &Path) -> Result<bool, Failed> {
        self.history().unpushed(dir)
    }

    fn unbranched(&self, dir: &Path) -> Result<bool, Failed> {
        self.history().unbranched(dir)
    }

    fn merge_file(&self, mine: &Path, base: &Path, new: &Path) -> Result<String, Failed> {
        self.tree().merge_file(mine, base, new)
    }

    fn prune_worktrees(&self, dir: &Path) {
        self.worktree().prune_worktrees(dir);
    }

    fn repair_worktrees(&self, dir: &Path) -> Result<(), Failed> {
        self.worktree().repair_worktrees(dir)
    }

    fn set_aside(&self, dir: &Path, what: SetAside) -> Result<Option<Aside>, Failed> {
        self.stash().set_aside(dir, what)
    }

    fn bring_back(&self, dir: &Path, aside: &Aside, with_index: bool) -> Result<(), Failed> {
        self.stash().bring_back(dir, aside, with_index)
    }

    fn stashes(&self, dir: &Path) -> Result<Vec<(Aside, String)>, Failed> {
        self.stash().stashes(dir)
    }

    fn drop_stash(&self, dir: &Path, aside: &Aside) -> Result<(), Failed> {
        self.stash().drop_stash(dir, aside)
    }

    fn reset_hard(&self, dir: &Path) -> Result<(), Failed> {
        self.diff().reset_hard(dir)
    }

    fn remove_untracked(&self, dir: &Path) -> Result<(), Failed> {
        self.diff().remove_untracked(dir)
    }

    fn add_all(&self, dir: &Path) -> Result<(), Failed> {
        self.diff().add_all(dir)
    }

    fn top_level(&self, dir: &Path) -> Option<PathBuf> {
        self.history().top_level(dir)
    }

    fn current_branch(&self, dir: &Path) -> Option<String> {
        self.history().current_branch(dir)
    }

    fn remote_url(&self, dir: &Path) -> Option<String> {
        self.remote().remote_url(dir)
    }

    fn expanded_url(&self, dir: &Path) -> Option<String> {
        self.remote().expanded_url(dir)
    }

    fn newest_tag(&self, dir: &Path) -> Option<String> {
        self.history().newest_tag(dir)
    }

    fn tags_merged(&self, dir: &Path, into: &str) -> Result<Vec<String>, Failed> {
        self.history().tags_merged(dir, into)
    }

    fn remotes(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        self.remote().remotes(dir)
    }

    fn upstream_branch(&self, dir: &Path) -> Result<String, Failed> {
        self.history().upstream_branch(dir)
    }

    fn head_remote(&self, dir: &Path) -> Option<String> {
        self.history().head_remote(dir)
    }

    fn fetch_from(&self, dir: &Path, remote: &str, refs: &[String]) -> Result<(), Failed> {
        self.remote().fetch_from(dir, remote, refs)
    }

    fn titles(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
        most: usize,
    ) -> Result<Vec<(String, String)>, Failed> {
        self.history().titles(dir, from, to, most)
    }

    fn merge_ff(&self, dir: &Path, target: &str) -> Result<(), Failed> {
        self.tree().merge_ff(dir, target)
    }

    fn restore(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        self.diff().restore(dir, paths)
    }

    fn prefix(&self, dir: &Path) -> Result<String, Failed> {
        self.history().prefix(dir)
    }

    fn origin_symrefs(&self, dir: &Path) -> Result<String, Failed> {
        self.remote().origin_symrefs(dir)
    }

    fn fetch_ref(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        self.remote().fetch_ref(dir, branch)
    }

    fn ls_tree(&self, dir: &Path, tree: &str) -> Result<Vec<(String, bool)>, Failed> {
        self.tree().ls_tree(dir, tree)
    }

    fn diff_paths(
        &self,
        dir: &Path,
        old: &str,
        new: &str,
        paths: &[String],
    ) -> Result<String, Failed> {
        self.diff().diff_paths(dir, old, new, paths)
    }

    fn grep_at(
        &self,
        dir: &Path,
        words: &[String],
        rev: Option<String>,
        paths: &[String],
    ) -> Result<(bool, String), Failed> {
        self.diff().grep_at(dir, words, rev.as_deref(), paths)
    }

    fn object_kind(&self, dir: &Path, object: &str) -> Result<String, Failed> {
        self.tree().object_kind(dir, object)
    }

    fn fetch_prune(&self, dir: &Path) -> Result<(), Failed> {
        self.remote().fetch_prune(dir)
    }

    fn checkout_branch(&self, dir: &Path, branch: &str, target: &str) -> Result<(), Failed> {
        self.history().checkout_branch(dir, branch, target)
    }

    fn commit_file(&self, dir: &Path, message: &Path) -> Result<(), Failed> {
        self.history().commit_file(dir, message)
    }

    fn push_branch(&self, dir: &Path, branch: &str) -> Result<(), Failed> {
        self.remote().push_branch(dir, branch)
    }

    fn intent_to_add(&self, dir: &Path) -> Result<Vec<String>, Failed> {
        self.diff().intent_to_add(dir)
    }

    fn unstage_paths(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        self.diff().unstage_paths(dir, paths)
    }

    fn add_intent(&self, dir: &Path, paths: &[String]) -> Result<(), Failed> {
        self.diff().add_intent(dir, paths)
    }

    fn short_sha(&self, dir: &Path, rev: &str) -> Result<CommitSha, Failed> {
        self.history().short_sha(dir, rev)
    }

    fn reset_hard_to(&self, dir: &Path, rev: &str) -> Result<(), Failed> {
        self.diff().reset_hard_to(dir, rev)
    }

    fn cherry_ahead(&self, dir: &Path, upstream: &str) -> Result<bool, Failed> {
        self.history().cherry_ahead(dir, upstream)
    }
}

#[cfg(test)]
#[path = "tests/gitcli.rs"]
mod tests;
