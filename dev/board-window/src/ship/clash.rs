use super::clock::Clock;
use super::rebase::RebaseWorld;
use super::release::ShipRelease;
use super::world::Real;
use super::ShipWorld;
use crate::loops::prompts::On;
use crate::program::Program;
use crate::queue::Queue;
use crate::session::End;
use std::path::{Path, PathBuf};

const ROUNDS: usize = 5;
const CLASHES: [&str; 7] = ["UU", "AA", "DU", "UD", "AU", "UA", "DD"];

pub struct Clash<'a> {
    pub w: &'a mut Real,
    pub session: &'a mut dyn FnMut(&str, &str) -> End,
}

impl Clash<'_> {
    pub fn drivers(tools: &Path) -> Vec<String> {
        let (t, run) = (tools.display(), Program::run_line(tools));
        let pairs = [
            format!("core.attributesFile={t}/runner/changelog.attributes"),
            format!("merge.changelog.driver={run} changelog-merge %O %A %B"),
            "merge.keepmain.driver=true".to_string(),
        ];
        pairs
            .into_iter()
            .flat_map(|pair| ["-c".to_string(), pair])
            .collect()
    }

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

    const RETIRED: [&'static str; 1] = ["crates/ticket-workflow/tests/testsuite/code_shape.json"];

    fn settles(path: &str) -> bool {
        Self::RETIRED.contains(&path)
            || (path.starts_with("docs/")
                && Path::new(path).extension().is_some_and(|e| e == "png"))
    }

    fn pictures(q: &Queue, dir: &Path) -> bool {
        let git = |args: &[&str]| q.branch.run(dir, args, "").ok();
        let go_on = || {
            q.branch
                .run_env(
                    dir,
                    &["rebase", "--continue"],
                    "",
                    &[("GIT_EDITOR", "true")],
                )
                .ok()
        };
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
            if clashes.iter().any(|(_, path)| !Self::settles(path)) {
                return false;
            }
            for (code, path) in clashes {
                match code {
                    _ if Self::RETIRED.contains(&path) => git(&["rm", "-q", "--", path]),
                    "UD" | "DD" => git(&["rm", "-q", "--", path]),
                    "DU" => {
                        git(&["checkout", "-q", "--theirs", "--", path])
                            && git(&["add", "--", path])
                    }
                    _ => {
                        git(&["checkout", "-q", "--ours", "--", path]) && git(&["add", "--", path])
                    }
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
        ShipWorld::fix_tree(&*self.w, sha)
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
            .chain([
                "rebase",
                "-q",
                "-f",
                "--exec",
                "git commit --amend --no-edit --reset-author --no-verify",
            ])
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
        ShipRelease::say(&*self.w, line);
    }

    fn sleep(&mut self, seconds: u64) {
        Clock::sleep(&*self.w, seconds);
    }
}

#[cfg(test)]
#[path = "tests/clash.rs"]
mod tests;
