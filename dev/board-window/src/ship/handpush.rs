use super::cargo::{Checks, SlotWait};
use super::cicheck::CiCheck;
use super::clash::Clash;
use super::clock::Clock;
use super::git::Git;
use super::held::{Door, Held};
use super::lane::Lane;
use super::push::{Broke, Push, QuickEnd};
use super::release::ShipRelease;
use super::steps::Steps;
use super::trylock::{TryLock, TryLockGuard};
use super::world::Real;
use super::wrong::Failing;
use super::{short, Replayed, MAIN};
use crate::cmds::targetsweep::Worktrees;
use crate::error::Error;
use crate::queue::branch::Branch;
use crate::queue::Queue;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub trait Checkout {
    fn head(&self) -> String;
    fn rebase(&self) -> Result<(), Vec<String>>;
    fn push(&self, sha: &str) -> Result<(), Error>;
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum NoTurn {
    #[error("git cannot read {}", .0.display())]
    Unreadable(PathBuf),
    #[error("another push by hand runs in this folder")]
    Busy,
}

pub struct Here {
    pub dir: PathBuf,
    pub branch: Branch,
}

impl Here {
    pub fn git(&self) -> Command {
        self.git_with(std::env::vars_os())
    }

    pub fn git_with(&self, vars: impl IntoIterator<Item = (OsString, OsString)>) -> Command {
        let mut git = self.branch.command(&self.dir);
        git.stdin(Stdio::null())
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

    pub fn turn(&self) -> Result<TryLockGuard, NoTurn> {
        let git_dir = self.out(&["rev-parse", "--absolute-git-dir"]);
        if git_dir.is_empty() || self.head().is_empty() {
            return Err(NoTurn::Unreadable(self.dir.clone()));
        }
        TryLock::guard(&Path::new(&git_dir).join("hand-push.lock")).ok_or(NoTurn::Busy)
    }

    fn out(&self, args: &[&str]) -> String {
        self.git()
            .args(args)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default()
    }

    fn driven(&self, args: &[&str]) -> bool {
        self.git()
            .args(Clash::drivers(&self.branch.tools))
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

    fn push(&self, sha: &str) -> Result<(), Error> {
        if sha.is_empty() {
            return Err(Error::Refused("no commit to push".to_string()));
        }
        let to_main = format!("{sha}:main");
        let ran = self
            .branch
            .run_command(self.git(), &["push", "-q", "origin", &to_main], "");
        eprint!("{}", ran.stderr);
        if ran.ok() {
            Ok(())
        } else {
            Err(Error::Refused(ran.refusal()))
        }
    }
}

const TRIES: u32 = 5;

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
        let Some(sha) = Self::rebased(git, release, here) else {
            return 1;
        };
        if let Err(broke) = Push::dev_checked(git, release, &sha) {
            Self::unchecked(release, "dev", broke.as_ref());
            return 1;
        }
        let checks = Push::needed(git, &old, &sha);
        if !checks.is_empty() && !Self::checked(clock, git, release, &sha, checks) {
            return 1;
        }
        i32::from(!Self::landed(clock, git, release, here, sha))
    }

    fn landed(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        here: &dyn Checkout,
        mut sha: String,
    ) -> bool {
        let rebase = |sha: &str| {
            if !Self::still_at(release, here, sha) {
                return Replayed::Clashes;
            }
            Self::rebased(git, release, here).map_or(Replayed::Clashes, Replayed::On)
        };
        let mut replays = 0;
        let mut tries = 1;
        let mut door = None;
        loop {
            if door.is_none() {
                door = Some(Door::take(release, "landing by hand", "lands on main"));
                git.fetch();
            }
            sha = match Push::over_main(clock, git, release, &rebase, &sha, &mut replays) {
                Ok(over) => over,
                Err(broke) => {
                    if let Some(broke) = broke {
                        let dev = broke.failing == Failing::Dev;
                        Self::unchecked(release, if dev { "dev" } else { "full" }, Some(&broke));
                    }
                    return false;
                }
            };
            let held = Held::take(release, "push to main", "pushes to main");
            let pushed = here.push(&sha);
            drop(held);
            let Err(why) = pushed else {
                release.say(&format!("  pushed {} to main", short(&sha)));
                return true;
            };
            release.say(&format!("  the push to main failed: {why}"));
            git.fetch();
            if !git.is_ancestor(MAIN, &sha) {
                continue;
            }
            if tries == TRIES {
                release.say(&format!(
                    "  refused {TRIES} times: stopping, nothing pushed"
                ));
                return false;
            }
            door = None;
            Push::wait_push(clock, git, release, tries);
            tries += 1;
        }
    }

    fn still_at(release: &dyn ShipRelease, here: &dyn Checkout, sha: &str) -> bool {
        let head = here.head();
        if head.is_empty() {
            release.say("  git could not read the folder's commit: nothing pushed");
        } else if head != sha {
            release.say(&format!(
                "  the folder has a new commit {} since the check: nothing pushed, run hand-push again",
                short(&head)
            ));
        }
        head == sha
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
        let wait = if cloud.is_ok() {
            SlotWait::SkipIfBusy
        } else {
            SlotWait::Block
        };
        let fallback = match Push::quick_checked(clock, release, sha, &checks, wait) {
            Ok(QuickEnd::Passed) => Steps::Rest,
            Ok(QuickEnd::Skipped) => Steps::All,
            Err(broke) => {
                if let Ok(run) = cloud {
                    run.cancel();
                }
                Self::unchecked(release, "quick", broke.as_ref());
                return false;
            }
        };
        let cloud = CiCheck::settled(CiCheck::finished(cloud, &never));
        if let Err(broke) = Push::judged(clock, release, sha, checks, cloud, fallback) {
            Self::unchecked(release, "full", broke.as_ref());
            return false;
        }
        true
    }

    fn unchecked(release: &dyn ShipRelease, which: &str, broke: Option<&Broke>) {
        match broke.map(|b| b.log.as_str()).filter(|log| !log.is_empty()) {
            Some(log) => {
                release.say(&format!(
                    "  the {which} check did not pass: nothing pushed · log: {log}"
                ));
            }
            None => {
                release.say(&format!("  the {which} check did not pass: nothing pushed"));
            }
        }
    }

    pub fn lane(head: &str) -> Lane {
        let own = Lane::by_hand(head);
        Lane {
            fix: own.fix,
            tag: own.tag,
            ..Lane::of("", "", "a push by hand", "")
        }
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        if !args.is_empty() {
            eprintln!("usage: prw-dev run hand-push");
            return 2;
        }
        let q = Queue::at(tools);
        let here = Here {
            dir: std::env::current_dir().unwrap_or_default(),
            branch: q.branch.clone(),
        };
        let w = Real::on(q, Self::lane(&here.head()));
        let _turn = match here.turn() {
            Ok(turn) => turn,
            Err(why) => {
                w.say(&format!("  {why}: nothing pushed"));
                return 1;
            }
        };
        w.say_seeds();
        let code = Self::run(&w, &w, &w, &here);
        Worktrees::drop_hand(tools, &w.q.branch.repo, &w.fix());
        code
    }
}
