// An item moved onto a main that moved (it was runner/ts/rebase.ts, and before that the shell runner's rebase_fix and the two
// replays that called it: the push's over a release or the other runner's item, the loop's onto the item before after a fix):
// git's rebase, with the merge drivers (CHANGELOG.md, BUILDING.md, the test ratchet) and the docs pictures settled; any other clash
// gets one short session in the fix folder. A session the network or the API dropped: the same rebase again later, never a stop
// (2026-10-06: the Mac offline for an hour; the maintainer: "yes go"). Pure: the runner's world comes in as a RebaseWorld, the
// real one in clash.rs.
use super::short;
use crate::session::End;
use std::path::{Path, PathBuf};

/// Seconds before the rebase again after the network dropped, doubled each time up to `LONGEST_WAIT`
pub const FIRST_WAIT: u64 = 300;
pub const LONGEST_WAIT: u64 = 3600;

pub trait RebaseWorld {
    /// The fix folder as a session names it: ../pr-watch-work/fix (the bug runner's bugfix, the tests runner's testfix-fix)
    fn fix_name(&mut self) -> String;
    /// The fix folder itself
    fn fix_dir(&mut self) -> PathBuf;
    /// git fetch origin in the clone, its SSH noise left out
    fn fetch(&mut self);
    fn is_ancestor(&mut self, a: &str, b: &str) -> bool;
    fn merge_base(&mut self, a: &str, b: &str) -> String;
    /// The sha a name (origin/main) points at now
    fn resolve(&mut self, name: &str) -> String;
    /// The sha checked out in that folder
    fn head(&mut self, dir: &Path) -> String;
    /// `sha` checked out there, detached
    fn checkout(&mut self, dir: &Path, sha: &str) -> bool;
    /// The fix folder clean at `sha` (a worktree of the clone)
    fn fix_tree(&mut self, sha: &str) -> bool;
    /// `sha` checked out in `dir`, its commits after `from` ("": those not on `onto`) rebased onto `onto`: git's rebase, then
    /// the docs pictures; false: the rebase stopped (left as it is)
    fn rebase(&mut self, dir: &Path, sha: &str, onto: &str, from: &str) -> bool;
    /// The files a stopped rebase left in conflict there
    fn conflicts(&mut self, dir: &Path) -> Vec<String>;
    /// A stopped rebase there given up
    fn abort(&mut self, dir: &Path);
    /// One Claude session in the clone
    fn session(&mut self, task: &str, label: &str) -> End;
    /// A queue.log line
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
}

/// The rebase of an item onto a main that moved
pub struct Rebase;

impl Rebase {
    /// The rebase session's task; `fix`: the fix folder's name. It runs no tests, as the build and the fix sessions: the ship checks
    /// only that scripts parse and the tests job tests each release (2026-10-07: a rebase session that ran a test module was refused
    /// it, ended FAILED, and the bug runner stopped for 12 h)
    pub fn prompt(sha: &str, onto: &str, from: &str, fix: &str) -> String {
        format!(
            "A rebase stopped with conflicts in {fix}: the queue item {sha} (commits {from}..{sha}) is being moved onto {onto} (main, or \
             the item before it after a fix). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read \
             BUILDING.md's Rules for building. In {fix} only: resolve each conflict keeping both sides' intent; where both sides changed the \
             same words for the same reason, keep {onto}'s. CHANGELOG.md: the item's '### ' section under '## Unreleased', released \
             sections untouched. Then GIT_EDITOR=true git rebase --continue until it is done, and check that the Python and shell files \
             you resolved still parse (python3 -m py_compile, bash -n); fix what does not there (amend). Run no tests at all, not even a \
             module or a test file: the tests job tests each release. Do not touch ../pr-watch-work/dev, ../pr-watch-work/bugs or \
             ../pr-watch-work/test. Never end your reply while something of yours runs. End with exactly one last line: READY <full sha \
             of the rebased item> rebase, or FAILED rebase · <why>."
        )
    }

    /// `from`..`sha` moved onto `onto` in the fix folder: the new sha, "" when it could not
    pub fn fix(w: &mut dyn RebaseWorld, sha: &str, onto: &str, from: &str) -> String {
        let target = w.resolve(onto); // main as the session got it: it may move while the session runs
        let fix = w.fix_dir();
        let mut wait = FIRST_WAIT;
        loop {
            w.fix_tree(sha);
            if w.rebase(&fix, sha, onto, from) {
                return w.head(&fix);
            }
            let clash = w.conflicts(&fix).join(" ");
            w.say(&format!(
                "  {} clashes with main ({clash}): a short session settles it",
                short(sha)
            ));
            let task = Self::prompt(sha, onto, from, &w.fix_name());
            let end = w.session(&task, "rebase");
            let moved = if end.result.starts_with("READY") {
                end.result.split_whitespace().nth(1).unwrap_or("")
            } else {
                ""
            };
            if !moved.is_empty() && w.is_ancestor(&target, moved) {
                return moved.to_string();
            }
            w.abort(&fix);
            if !end.result.is_empty() || (!end.offline && !end.login) {
                return String::new();
            }
            if end.login {
                w.say("  the login failed: the rebase again once it works"); // the login wait holds the next session
            } else {
                w.say(&format!(
                    "  the network or the API is down: the rebase again in {} min",
                    wait / 60
                ));
                w.sleep(wait);
            }
            w.fetch();
            wait = (wait * 2).min(LONGEST_WAIT);
        }
    }

    /// `sha`'s commits after `from` ("": those not on `onto`) replayed onto `onto` in `dir`, checked out there: git's rebase, else
    /// `Rebase::fix`'s session. The new sha, "" when it could not
    pub fn replay(
        w: &mut dyn RebaseWorld,
        dir: &Path,
        sha: &str,
        onto: &str,
        from: &str,
    ) -> String {
        if w.rebase(dir, sha, onto, from) {
            return w.head(dir);
        }
        w.abort(dir);
        let fork = if from.is_empty() {
            w.merge_base(onto, sha)
        } else {
            from.to_string()
        };
        let moved = Self::fix(w, sha, onto, &fork);
        if !moved.is_empty() && w.checkout(dir, &moved) {
            w.head(dir)
        } else {
            String::new()
        }
    }
}
