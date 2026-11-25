// The world of a replay (rebase.rs), read and written for real (it was the replay's entries of runner/ts/shipworld.mjs, with
// runner/rebase-resolve.sh): git in the clone, in the folder the item is replayed in and in the fix folder, with the merge
// drivers; the docs pictures a driver cannot settle; the short session, which the caller gives (world.rs's `replay_in` starts a
// real one in the clone, a test a made-up one).
use super::rebase::RebaseWorld;
use super::world::Real;
use super::{ShipWorld, World};
use crate::loops::prompts::On;
use crate::program::Program;
use crate::queue::Queue;
use crate::session::End;
use std::path::{Path, PathBuf};

const ROUNDS: usize = 5; // the stops of one rebase the pictures step settles, at most
const CLASHES: [&str; 7] = ["UU", "AA", "DU", "UD", "AU", "UA", "DD"]; // git status's codes of a file in conflict

/// A replay's world: the shipping's, and the session a clash gets (its task and label)
pub struct Clash<'a> {
    pub w: &'a mut Real,
    pub session: &'a mut dyn FnMut(&str, &str) -> End,
}

impl Clash<'_> {
    /// The merge drivers a replay picks with: CHANGELOG.md and the test ratchet merge by themselves, docs pictures keep main's
    /// (runner/changelog.attributes; the drivers are the program's own parts, cmds/mergedrivers.rs)
    pub fn drivers(tools: &Path) -> Vec<String> {
        let (t, run) = (tools.display(), Program::run_line(tools));
        let pairs = [
            format!("core.attributesFile={t}/runner/changelog.attributes"),
            format!("merge.changelog.driver={run} changelog-merge %O %A %B"),
            "merge.keepmain.driver=true".to_string(),
            format!("merge.ratchet.driver={run} ratchet-merge %O %A %B"),
        ];
        pairs
            .into_iter()
            .flat_map(|pair| ["-c".to_string(), pair])
            .collect()
    }

    /// A rebase stopped in `dir`
    fn going(q: &Queue, dir: &Path) -> bool {
        ["rebase-merge", "rebase-apply"].iter().any(|name| {
            let path = q
                .branch
                .run(dir, &["rev-parse", "--git-path", name], "")
                .stdout
                .trim()
                .to_string();
            !path.is_empty() && dir.join(path).is_dir()
        })
    }

    /// A stopped rebase in `dir` finished when every conflict is a docs picture (docs/**/*.png; it was runner/rebase-resolve.sh).
    /// Releases retake those pictures, so a picture both sides changed keeps main's (the merge driver keepmain does that); here the
    /// cases a driver cannot: deleted by the item and changed by main: deleted; deleted by main and changed by the item: the item's.
    /// False: no rebase stopped here (the step before failed some other way), or any other conflict; the rebase is left as it is
    /// (the caller gives it up)
    fn pictures(q: &Queue, dir: &Path) -> bool {
        let git = |args: &[&str]| q.branch.run(dir, args, "").ok();
        let go_on = || git(&["-c", "core.editor=true", "rebase", "--continue"]);
        if !Self::going(q, dir) {
            return false;
        }
        for _ in 0..ROUNDS {
            if !Self::going(q, dir) {
                return true;
            }
            let status = q.branch.run(dir, &["status", "--porcelain"], "").stdout;
            let clashes: Vec<(&str, &str)> = status
                .lines()
                .filter_map(|line| line.split_once(' '))
                .filter(|(code, _)| CLASHES.contains(code))
                .collect();
            if clashes.is_empty() {
                if go_on() {
                    continue;
                }
                return false;
            }
            if clashes
                .iter()
                .any(|(_, path)| !(path.starts_with("docs/") && path.ends_with(".png")))
            {
                return false;
            }
            for (code, path) in clashes {
                match code {
                    "UD" | "DD" => git(&["rm", "-q", "--", path]), // the item deleted it: deleted
                    "DU" => {
                        git(&["checkout", "-q", "--theirs", "--", path])
                            && git(&["add", "--", path])
                    } // main deleted it: the item's
                    _ => {
                        git(&["checkout", "-q", "--ours", "--", path]) && git(&["add", "--", path])
                    } // both changed: main's
                };
            }
            go_on();
        }
        false
    }
}

impl RebaseWorld for Clash<'_> {
    fn fix_name(&mut self) -> String {
        On::shown(&self.w.lane.fix)
    }

    fn fix_dir(&mut self) -> PathBuf {
        self.w.fix()
    }

    fn fetch(&mut self) {
        self.w.quiet(&["fetch", "-q", "origin"]);
    }

    fn is_ancestor(&mut self, a: &str, b: &str) -> bool {
        self.w.git(&["merge-base", "--is-ancestor", a, b]).ok()
    }

    fn merge_base(&mut self, a: &str, b: &str) -> String {
        self.w.out(&["merge-base", a, b])
    }

    fn resolve(&mut self, name: &str) -> String {
        self.w.out(&["rev-parse", name])
    }

    fn head(&mut self, dir: &Path) -> String {
        self.w
            .q
            .branch
            .run(dir, &["rev-parse", "HEAD"], "")
            .stdout
            .trim()
            .to_string()
    }

    fn checkout(&mut self, dir: &Path, sha: &str) -> bool {
        self.w
            .q
            .branch
            .run(dir, &["checkout", "-q", "--detach", sha], "")
            .ok()
    }

    fn fix_tree(&mut self, sha: &str) -> bool {
        ShipWorld::fix_tree(&mut *self.w, sha)
    }

    fn rebase(&mut self, dir: &Path, sha: &str, onto: &str, from: &str) -> bool {
        let q = &self.w.q;
        let with = Self::drivers(&q.tools);
        let moved: &[&str] = if from.is_empty() {
            &[onto]
        } else {
            &["--onto", onto, from]
        };
        let rebase: Vec<&str> = with
            .iter()
            .map(String::as_str)
            .chain(["rebase", "-q"])
            .chain(moved.iter().copied())
            .collect();
        (q.branch
            .run(dir, &["checkout", "-q", "--detach", sha], "")
            .ok()
            && q.branch.run(dir, &rebase, "").ok())
            || Self::pictures(q, dir)
    }

    fn conflicts(&mut self, dir: &Path) -> Vec<String> {
        let files = self
            .w
            .q
            .branch
            .run(dir, &["diff", "--name-only", "--diff-filter=U"], "")
            .stdout;
        files
            .lines()
            .filter(|line| !line.is_empty())
            .map(String::from)
            .collect()
    }

    fn abort(&mut self, dir: &Path) {
        self.w.q.branch.run(dir, &["rebase", "--abort"], "");
    }

    fn session(&mut self, task: &str, label: &str) -> End {
        (self.session)(task, label)
    }

    fn say(&mut self, line: &str) {
        World::say(&mut *self.w, line);
    }

    fn sleep(&mut self, seconds: u64) {
        World::sleep(&mut *self.w, seconds);
    }
}

#[cfg(test)]
#[path = "tests/clash.rs"]
mod tests;
