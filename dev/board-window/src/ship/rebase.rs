use super::short;
use crate::session::End;
use std::path::{Path, PathBuf};

pub const FIRST_WAIT: u64 = 300;
pub const LONGEST_WAIT: u64 = 3600;

pub trait RebaseWorld {
    fn fix_name(&mut self) -> String;
    fn fix_dir(&mut self) -> PathBuf;
    fn fetch(&mut self);
    fn is_ancestor(&mut self, a: &str, b: &str) -> bool;
    fn merge_base(&mut self, a: &str, b: &str) -> String;
    fn resolve(&mut self, name: &str) -> String;
    fn head(&mut self, dir: &Path) -> String;
    fn checkout(&mut self, dir: &Path, sha: &str) -> bool;
    fn fix_tree(&mut self, sha: &str) -> bool;
    fn rebase(&mut self, dir: &Path, sha: &str, onto: &str, from: &str) -> bool;
    fn conflicts(&mut self, dir: &Path) -> Vec<String>;
    fn abort(&mut self, dir: &Path);
    fn session(&mut self, task: &str, label: &str) -> End;
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
}

pub struct Rebase;

impl Rebase {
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

    pub fn fix(w: &mut dyn RebaseWorld, sha: &str, onto: &str, from: &str) -> String {
        let target = w.resolve(onto);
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
            crate::standing::update_current(|s, now| {
                s.set_stage(crate::standing::Stage::Rebase, "", now);
            });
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
            if !end.result.is_empty() || (!end.offline && !end.cutoff.login) {
                return String::new();
            }
            if end.cutoff.login {
                crate::standing::update_current(|s, now| {
                    s.set_wait(crate::standing::WaitWhy::Login, None, now);
                });
                w.say("  the login failed: the rebase again once it works");
            } else {
                crate::standing::update_current(|s, now| {
                    s.set_wait(crate::standing::WaitWhy::Network, None, now);
                });
                w.say(&format!(
                    "  the network or the API is down: the rebase again in {} min",
                    wait / 60
                ));
                w.sleep(wait);
                crate::standing::update_current(crate::standing::Standing::clear_wait);
            }
            w.fetch();
            wait = (wait * 2).min(LONGEST_WAIT);
        }
    }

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
