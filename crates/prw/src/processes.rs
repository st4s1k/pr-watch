//! The process list (`ps`): who runs, under whom. One reader for the words that need to tell which process called them:
//! `prw wait-build` (the builds outside the caller's tree) and `prw claim-ticket` (the session that runs it).
use std::process::Command;
use std::time::Duration;

use prw_core::process;
use prw_core::wire::{usage, Failure};

const ASK: Duration = Duration::from_secs(5);

/// One line of the process list.
#[derive(Clone)]
pub(crate) struct Running {
    pub pid: u32,
    pub ppid: u32,
    pub command: String,
}

/// The processes that run now.
pub(crate) struct Processes(pub Vec<Running>);

impl Processes {
    #[allow(clippy::disallowed_methods)] // stray: the process list has no owner module
    pub fn list() -> Result<Self, Failure> {
        let mut command = Command::new("ps");
        command.args(["-axwwo", "pid=,ppid=,command="]);
        let said = process::run(command, "ps", ASK)
            .map_err(|_| usage("ps did not answer"))?
            .out;
        Ok(Self(said.lines().filter_map(Self::line).collect()))
    }

    fn line(line: &str) -> Option<Running> {
        let mut words = line.split_whitespace();
        let (pid, ppid) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        let command = words.collect::<Vec<_>>().join(" ");
        Some(Running { pid, ppid, command })
    }

    /// The parents of `pid`, nearest first, up to the top of the tree.
    pub fn ancestors(&self, pid: u32) -> Vec<u32> {
        let parent_of = |pid: u32| self.0.iter().find(|one| one.pid == pid).map(|one| one.ppid);
        let mut ancestors = vec![];
        let mut at = pid;
        while let Some(up) = parent_of(at).filter(|up| *up != 0 && !ancestors.contains(up)) {
            ancestors.push(up);
            at = up;
        }
        ancestors
    }

    /// The program of a command line: its first word, without the folder (a `./` path stays whole).
    pub fn program(command: &str) -> &str {
        let first = command.split_whitespace().next().unwrap_or("");
        if first.starts_with("./") {
            first
        } else {
            first.rsplit('/').next().unwrap_or(first)
        }
    }
}
