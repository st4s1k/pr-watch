use std::collections::HashSet;
use std::thread;
use std::time::Duration;

use prw_core::programs::Programs;
use prw_processes::{Process, Processes};
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::hostpath::HostPath;
use prw_types::System;

const LAUNCHER: &str = "org.codehaus.plexus.classworlds.launcher.Launcher";
const LOOKERS: [&str; 6] = ["ps", "pgrep", "grep", "prw", "pr-watch", "ticket-workflow"];
const INTERPRETERS: [&str; 3] = ["sh", "bash", "zsh"];
const SESSION: &str = "pr-watch-session";
const NEXTEST: &str = "cargo-nextest";

pub struct BuildWait {
    poll: Duration,
    cap: Duration,
}

impl BuildWait {
    const POLL: Duration = Duration::from_secs(5);
    const CAP: Duration = Duration::from_mins(30);

    pub fn word() -> Self {
        Self {
            poll: Self::POLL,
            cap: Self::CAP,
        }
    }

    pub fn run(&self, programs: &dyn Programs) -> Reply {
        self.wait(|| Self::list(programs))
    }

    fn list(programs: &dyn Programs) -> Result<Vec<Process>, Failure> {
        programs
            .processes()
            .map(|all| all.0)
            .map_err(|why| usage(format!("the list of processes did not answer: {why}")))
    }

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

    fn program(command: &str) -> &str {
        let first = command.split_whitespace().next().unwrap_or("");
        if first.starts_with("./") {
            first
        } else {
            HostPath::name(System::current(), first)
        }
    }

    fn looks(words: &[&str]) -> bool {
        words.iter().any(|word| {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            LOOKERS.contains(&word)
        })
    }

    fn others(all: Vec<Process>) -> Vec<Process> {
        let own = std::process::id();
        let processes = Processes(all);
        let ancestors = processes.ancestors(own);
        let all = &processes.0;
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
        all.iter()
            .filter(|one| !tree.contains(&one.pid) && Self::is_build(&one.command))
            .filter(|one| {
                processes
                    .ancestors(one.pid)
                    .iter()
                    .any(|pid| is_session(&pid))
            })
            .cloned()
            .collect()
    }

    fn wait(&self, list: impl Fn() -> Result<Vec<Process>, Failure>) -> Reply {
        let began = prw_types::clock::begin();
        let mut last: Option<Process> = None;
        loop {
            let Some(build) = Self::others(list()?).into_iter().next() else {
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
