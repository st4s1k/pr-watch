//! `prw wait-build`: a build session waits until no other session's build runs. Only the process list tells: a build is
//! a Maven launcher or a program the guard counts as a build, and the caller's own session (its Claude Code and all
//! below it) is not "another session".

use std::collections::HashSet;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use prw_core::process;
use prw_core::wire::{refused, usage, Failure, Reply};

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
const ASK: Duration = Duration::from_secs(5);

/// One line of the process list.
#[derive(Clone)]
struct Running {
    pid: u32,
    ppid: u32,
    command: String,
}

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

    #[allow(clippy::disallowed_methods)] // stray: the process list has no owner module
    fn running() -> Result<Vec<Running>, Failure> {
        let mut command = Command::new("ps");
        command.args(["-axwwo", "pid=,ppid=,command="]);
        let said = process::run(command, "ps", ASK)
            .map_err(|_| usage("ps did not answer"))?
            .out;
        Ok(said.lines().filter_map(Self::line).collect())
    }

    fn line(line: &str) -> Option<Running> {
        let mut words = line.split_whitespace();
        let (pid, ppid) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        let command = words.collect::<Vec<_>>().join(" ");
        Some(Running { pid, ppid, command })
    }

    fn program(command: &str) -> &str {
        let first = command.split_whitespace().next().unwrap_or("");
        if first.starts_with("./") {
            first
        } else {
            first.rsplit('/').next().unwrap_or(first)
        }
    }

    /// A script or a Python shows in `ps` as its interpreter, so the word after it is the program.
    fn is_build(command: &str) -> bool {
        let mut words: Vec<&str> = command.split_whitespace().collect();
        let mut name = Self::program(command).to_lowercase();
        if INTERPRETERS.iter().any(|word| *word == name) && words.len() > 1 {
            words.remove(0);
            name = Self::program(words[0]).to_string();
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
        let parent_of = |pid: u32| all.iter().find(|one| one.pid == pid).map(|one| one.ppid);
        let mut ancestors = vec![];
        let mut at = own;
        while let Some(up) = parent_of(at).filter(|up| *up != 0 && !ancestors.contains(up)) {
            ancestors.push(up);
            at = up;
        }
        let is_session = |pid: &&u32| {
            all.iter()
                .any(|one| one.pid == **pid && Self::program(&one.command) == SESSION)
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
