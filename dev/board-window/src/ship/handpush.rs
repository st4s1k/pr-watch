use super::cargo::Checks;
use super::cicheck::CiCheck;
use super::clash::Clash;
use super::clock::Clock;
use super::git::Git;
use super::held::{Door, Held};
use super::lane::Lane;
use super::push::Push;
use super::release::ShipRelease;
use super::steps::Steps;
use super::world::Real;
use super::wrong::Failing;
use super::{short, MAIN};
use crate::cmds::targetsweep::Worktrees;
use crate::queue::Queue;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub trait Checkout {
    fn head(&self) -> String;
    fn rebase(&self) -> Result<(), Vec<String>>;
    fn push(&self, sha: &str) -> bool;
}

pub struct Here {
    pub dir: PathBuf,
    pub tools: PathBuf,
}

impl Here {
    pub fn git(&self) -> Command {
        self.git_with(std::env::vars_os())
    }

    pub fn git_with(&self, vars: impl IntoIterator<Item = (OsString, OsString)>) -> Command {
        let mut git = Command::new("git");
        git.arg("-C")
            .arg(&self.dir)
            .stdin(Stdio::null())
            .env("GIT_TERMINAL_PROMPT", "0")
            .env_remove("GIT_CONFIG_COUNT")
            .env_remove("PRW_STATE_DIR");
        for (key, _) in vars {
            if let Some(name) = key.to_str() {
                if name.starts_with("GIT_CONFIG_KEY_") || name.starts_with("GIT_CONFIG_VALUE_") {
                    git.env_remove(name);
                }
            }
        }
        git
    }

    fn out(&self, args: &[&str]) -> String {
        self.git().args(args).output().map_or_else(
            |_| String::new(),
            |out| String::from_utf8_lossy(&out.stdout).trim().to_string(),
        )
    }

    fn done(&self, args: &[&str]) -> bool {
        self.git().args(args).status().is_ok_and(|s| s.success())
    }

    fn driven(&self, args: &[&str]) -> bool {
        self.git()
            .args(Clash::drivers(&self.tools))
            .args(args)
            .status()
            .is_ok_and(|s| s.success())
    }
}

impl Checkout for Here {
    fn head(&self) -> String {
        self.out(&["rev-parse", "HEAD"])
    }

    fn rebase(&self) -> Result<(), Vec<String>> {
        if self.driven(&["rebase", "--autostash", MAIN]) {
            return Ok(());
        }
        let clashing = self.out(&["diff", "--name-only", "--diff-filter=U"]);
        self.driven(&["rebase", "--abort"]);
        Err(clashing.lines().map(str::to_string).collect())
    }

    fn push(&self, sha: &str) -> bool {
        !sha.is_empty() && self.done(&["push", "origin", &format!("{sha}:main")])
    }
}

pub struct HandPush;

impl HandPush {
    pub fn run(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        here: &dyn Checkout,
    ) -> i32 {
        git.fetch();
        let old = here.head();
        let Some(mut sha) = Self::rebased(git, release, here) else {
            return 1;
        };
        if Push::dev_checked(git, release, &sha).is_err() {
            Self::unchecked(release, "dev");
            return 1;
        }
        let checks = Push::needed(git, &old, &sha);
        if !checks.is_empty() && !Self::checked(clock, git, release, &sha, checks) {
            return 1;
        }
        let _door = Door::take(release, "landing by hand", "lands on main");
        git.fetch();
        if !git.is_ancestor(MAIN, &sha) {
            let Some(moved) = Self::rebased(git, release, here) else {
                return 1;
            };
            if let Err(broke) = Push::replay_checked(clock, git, release, &sha, &moved) {
                let dev = broke.is_some_and(|broke| broke.failing == Failing::Dev);
                Self::unchecked(release, if dev { "dev" } else { "full" });
                return 1;
            }
            sha = moved;
        }
        let _held = Held::take(release, "push to main", "pushes to main");
        if !here.push(&sha) {
            release.say("  the push to main failed: nothing pushed");
            return 1;
        }
        release.say(&format!("  pushed {} to main", short(&sha)));
        0
    }

    fn rebased(git: &dyn Git, release: &dyn ShipRelease, here: &dyn Checkout) -> Option<String> {
        if let Err(files) = here.rebase() {
            release.say(&format!(
                "  the rebase on main clashes in {}: rebase undone, nothing pushed",
                files.join(", ")
            ));
            return None;
        }
        let new = here.head();
        let undoes = git.undoes_main(&new);
        if !undoes.is_empty() {
            release.say(&format!("  {}: nothing pushed", undoes.line()));
            return None;
        }
        Some(new)
    }

    fn checked(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        sha: &str,
        checks: Checks,
    ) -> bool {
        let never = || false;
        let cloud = git.ci_start(sha, &never);
        if Push::quick_checked(clock, release, sha, &checks).is_err() {
            if let Ok(run) = cloud {
                run.cancel();
            }
            Self::unchecked(release, "quick");
            return false;
        }
        let cloud = CiCheck::settled(CiCheck::finished(cloud, &never));
        let passed = Push::judged(clock, release, sha, checks, cloud, Steps::Rest).is_ok();
        if !passed {
            Self::unchecked(release, "full");
        }
        passed
    }

    fn unchecked(release: &dyn ShipRelease, which: &str) {
        release.say(&format!("  the {which} check did not pass: nothing pushed"));
    }

    pub fn lane(head: &str) -> Lane {
        Lane {
            fix: Lane::by_hand(head).fix,
            ..Lane::of("", "", "a push by hand", "")
        }
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        if !args.is_empty() {
            eprintln!("usage: prw-dev run hand-push");
            return 2;
        }
        let here = Here {
            dir: std::env::current_dir().unwrap_or_default(),
            tools: tools.to_path_buf(),
        };
        let w = Real::on(Queue::at(tools), Self::lane(&here.head()));
        w.say_seeds();
        let code = Self::run(&w, &w, &w, &here);
        Worktrees::drop_hand(tools, &w.q.branch.repo, &w.fix());
        code
    }
}
