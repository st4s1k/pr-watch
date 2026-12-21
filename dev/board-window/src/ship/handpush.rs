use super::clash::Clash;
use super::clock::Clock;
use super::git::Git;
use super::held::{Door, Held};
use super::lane::Lane;
use super::push::Push;
use super::release::ShipRelease;
use super::world::Real;
use super::{short, MAIN};
use crate::queue::Queue;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub trait Checkout {
    fn head(&self) -> String;
    fn rebase(&self) -> Result<(), Vec<String>>;
    fn push(&self) -> bool;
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

    fn push(&self) -> bool {
        self.done(&["push", "origin", "HEAD:main"])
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
        let _door = Door::take(release, "landing by hand", "lands on main");
        git.fetch();
        let old = here.head();
        if let Err(files) = here.rebase() {
            release.say(&format!(
                "  the rebase on main clashes in {}: rebase undone, nothing pushed",
                files.join(", ")
            ));
            return 1;
        }
        let new = here.head();
        let undoes = git.undoes_main(&new);
        if !undoes.is_empty() {
            release.say(&format!("  {}: nothing pushed", undoes.line()));
            return 1;
        }
        if Push::own_checked(clock, git, release, &old, &new).is_err() {
            release.say("  the full check did not pass: nothing pushed");
            return 1;
        }
        let _held = Held::take(release, "push to main", "pushes to main");
        if !here.push() {
            release.say("  the push to main failed: nothing pushed");
            return 1;
        }
        release.say(&format!("  pushed {} to main", short(&new)));
        0
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        if !args.is_empty() {
            eprintln!("usage: prw-dev run hand-push");
            return 2;
        }
        let w = Real::on(Queue::at(tools), Lane::of("", "", "a push by hand", ""));
        let here = Here {
            dir: std::env::current_dir().unwrap_or_default(),
            tools: tools.to_path_buf(),
        };
        Self::run(&w, &w, &w, &here)
    }
}
