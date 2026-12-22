use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::thread;
use std::time::Duration;

use prw_core::macwait::{Held, Macwait, Wait, BUILD_LIMIT};
use prw_core::programs::Programs;
use prw_processes::{HostCommand, Process, Processes};
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::System;

const LAUNCHER: &str = "org.codehaus.plexus.classworlds.launcher.Launcher";
const LOOKERS: [&str; 6] = ["ps", "pgrep", "grep", "prw", "pr-watch", "ticket-workflow"];
const INTERPRETERS: [&str; 3] = ["sh", "bash", "zsh"];
const NEXTEST: &str = "cargo-nextest";

pub struct BuildWait<'a> {
    state_dir: &'a StateDir,
    poll: Duration,
    cap: Duration,
}

struct OtherBuild {
    process: Process,
    wait: Wait,
}

impl<'a> BuildWait<'a> {
    const POLL: Duration = Duration::from_secs(5);

    pub fn word(state_dir: &'a StateDir) -> Self {
        Self {
            state_dir,
            poll: Self::POLL,
            cap: BUILD_LIMIT,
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

    fn is_of_this_app(&self, host: HostCommand) -> bool {
        host.state_dir
            .is_none_or(|folder| HostPath::same(Path::new(folder), self.state_dir))
    }

    fn own_tree(
        processes: &Processes,
        own: u32,
        hosts: &HashMap<u32, HostCommand>,
    ) -> HashSet<u32> {
        let ancestors = processes.ancestors(own);
        let base = ancestors
            .iter()
            .find(|pid| hosts.contains_key(pid))
            .or(ancestors.first());
        let mut below: HashSet<u32> = base.copied().into_iter().collect();
        loop {
            let before = below.len();
            below.extend(
                processes
                    .0
                    .iter()
                    .filter(|one| below.contains(&one.ppid))
                    .map(|one| one.pid)
                    .collect::<Vec<_>>(),
            );
            if below.len() == before {
                break;
            }
        }
        below.into_iter().chain(ancestors).chain([own]).collect()
    }

    fn others(&self, all: Vec<Process>) -> Vec<OtherBuild> {
        let own = std::process::id();
        let processes = Processes(all);
        let hosts: HashMap<u32, HostCommand> = processes
            .0
            .iter()
            .filter_map(|one| Some((one.pid, HostCommand::read(&one.command)?)))
            .collect();
        let host_above = |pid: u32| {
            let above = processes.ancestors(pid);
            above.iter().find_map(|pid| hosts.get(pid)).copied()
        };
        let name = |host: HostCommand| host.session.map(String::from);
        let waiter = host_above(own).and_then(name);
        let tree = Self::own_tree(&processes, own, &hosts);
        processes
            .0
            .iter()
            .filter(|one| !tree.contains(&one.pid) && Self::is_build(&one.command))
            .filter_map(|one| {
                let host = host_above(one.pid).filter(|host| self.is_of_this_app(*host))?;
                Some(OtherBuild {
                    process: one.clone(),
                    wait: Wait::Build {
                        of: name(host),
                        waiter: waiter.clone(),
                    },
                })
            })
            .collect()
    }

    fn mark(&self, held: &mut Option<Held>, wait: Wait) {
        if let Some(held) = held {
            held.turn_to(wait);
        } else {
            let folder = std::env::current_dir().unwrap_or_default();
            *held = Some(Macwait::new(self.state_dir).begin(&folder.to_string_lossy(), wait));
        }
    }

    fn wait(&self, list: impl Fn() -> Result<Vec<Process>, Failure>) -> Reply {
        let began = prw_types::clock::begin();
        let mut last: Option<Process> = None;
        let mut held: Option<Held> = None;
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
            let OtherBuild { process, wait } = build;
            if began.elapsed() >= self.cap {
                return Err(refused(format!(
                    "gave up after {}: pid {} still runs: {}",
                    Self::said(self.cap),
                    process.pid,
                    process.command
                )));
            }
            self.mark(&mut held, wait);
            last = Some(process);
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
