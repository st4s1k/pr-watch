//! `prw wait-build`: a build session waits until no other session's build runs. Only the process list tells: a build is
//! a Maven launcher or a program the guard counts as a build, and the caller's own session (its Claude Code and all
//! below it) is not "another session".

use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};

use prw_core::wire::{refused, Failure, Reply};

use crate::processes::{Processes, Running};

/// The whole word that makes a command Maven.
const LAUNCHER: &str = "org.codehaus.plexus.classworlds.launcher.Launcher";
/// The programs that only look at builds: their arguments may hold the pattern.
const LOOKERS: [&str; 4] = ["ps", "pgrep", "grep", "prw"];
/// The programs that run a script: the build tool is the word after them.
const INTERPRETERS: [&str; 3] = ["sh", "bash", "zsh"];
/// The program of a session's Claude Code.
const SESSION: &str = "claude";
/// What cargo runs for `cargo nextest`: the guard's list holds only `cargo`, which ends at once.
const NEXTEST: &str = "cargo-nextest";

pub struct BuildWait {
    poll: Duration,
    cap: Duration,
}

impl BuildWait {
    const POLL: Duration = Duration::from_secs(5);
    const CAP: Duration = Duration::from_secs(30 * 60);

    pub fn word() -> Self {
        Self {
            poll: Self::POLL,
            cap: Self::CAP,
        }
    }

    pub fn run(&self) -> Reply {
        self.wait(Self::running)
    }

    fn running() -> Result<Vec<Running>, Failure> {
        Processes::list().map(|processes| processes.0)
    }

    /// A script or a Python shows in `ps` as its interpreter, so the word after it is the program.
    fn is_build(command: &str) -> bool {
        let mut words: Vec<&str> = command.split_whitespace().collect();
        let mut name = Processes::program(command).to_lowercase();
        if INTERPRETERS.iter().any(|word| *word == name) && words.len() > 1 {
            words.remove(0);
            name = Processes::program(words[0]).to_string();
        }
        if LOOKERS.iter().any(|word| *word == name) {
            return false;
        }
        let rest = &words[1..];
        if name == "-c" && Self::looks(rest) {
            return false;
        }
        if name == NEXTEST {
            return rest.contains(&"run");
        }
        if name.starts_with("python") {
            return prw_guard::starts_build(&name, rest);
        }
        rest.contains(&LAUNCHER) || prw_guard::starts_build(&name, rest)
    }

    /// A shell script (`sh -c …`) that holds a looker among its words only looks for builds.
    fn looks(words: &[&str]) -> bool {
        words.iter().any(|word| {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            LOOKERS.contains(&word)
        })
    }

    /// The builds outside the caller's tree: the word, its ancestors and all below the session's Claude Code (below
    /// the parent when no ancestor is one).
    fn others(&self, all: Vec<Running>) -> Vec<Running> {
        let own = std::process::id();
        let processes = Processes(all);
        let ancestors = processes.ancestors(own);
        let all = processes.0;
        let is_session = |pid: &&u32| {
            all.iter()
                .any(|one| one.pid == **pid && Processes::program(&one.command) == SESSION)
        };
        let base = ancestors.iter().find(is_session).or(ancestors.first());
        let mut tree: HashSet<u32> = ancestors.iter().copied().chain([own]).collect();
        let mut below: HashSet<u32> = base.copied().into_iter().collect();
        loop {
            let before = below.len();
            below.extend(
                all.iter()
                    .filter(|one| below.contains(&one.ppid))
                    .map(|one| one.pid)
                    .collect::<Vec<_>>(),
            );
            if below.len() == before {
                break;
            }
        }
        tree.extend(below);
        all.into_iter()
            .filter(|one| !tree.contains(&one.pid) && Self::is_build(&one.command))
            .collect()
    }

    fn wait(&self, list: impl Fn() -> Result<Vec<Running>, Failure>) -> Reply {
        #[allow(clippy::disallowed_methods)] // the wait times real seconds, no state
        let began = Instant::now();
        let mut last: Option<Running> = None;
        loop {
            let Some(build) = self.others(list()?).into_iter().next() else {
                return Ok(match last {
                    None => "no other build\n".into(),
                    Some(one) => format!(
                        "waited {} for pid {}: {}\n",
                        Self::said(began.elapsed()),
                        one.pid,
                        one.command
                    ),
                });
            };
            if began.elapsed() >= self.cap {
                return Err(refused(format!(
                    "gave up after {}: pid {} still runs: {}",
                    Self::said(self.cap),
                    build.pid,
                    build.command
                )));
            }
            last = Some(build);
            thread::sleep(self.poll);
        }
    }

    fn said(time: Duration) -> String {
        let seconds = time.as_secs();
        match (seconds / 60, seconds % 60) {
            _ if seconds == 0 => format!("{} ms", time.as_millis()),
            (0, s) => format!("{s} s"),
            (m, 0) => format!("{m} min"),
            (m, s) => format!("{m} min {s} s"),
        }
    }
}

#[cfg(test)]
#[path = "tests/buildwords.rs"]
mod tests;
