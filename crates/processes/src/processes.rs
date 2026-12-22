use std::path::Path;

use crate::appcommand::AppCommand;
#[cfg(windows)]
use crate::processsnapshot::ProcessSnapshot;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub command: String,
}

impl Process {
    #[cfg(any(windows, test))]
    pub(crate) fn command_on_windows(program_file: &str, command_line: &str) -> String {
        let line = command_line.trim_start();
        let arguments = match line.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').map_or("", |(_, rest)| rest),
            None => line
                .split_once(char::is_whitespace)
                .map_or("", |(_, rest)| rest),
        };
        let program = match program_file.len().checked_sub(".exe".len()) {
            Some(at)
                if program_file
                    .get(at..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(".exe")) =>
            {
                &program_file[..at]
            }
            _ => program_file,
        };
        format!("{program} {}", arguments.trim())
            .trim_end()
            .to_string()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Processes(pub Vec<Process>);

impl Processes {
    pub const PS: [&str; 2] = ["-axwwo", "pid=,ppid=,stat=,command="];

    pub fn from_ps(text: &str) -> Self {
        Self(text.lines().filter_map(Self::ps_line).collect())
    }

    #[cfg(windows)]
    pub fn snapshot() -> std::io::Result<Self> {
        ProcessSnapshot::take().map(|taken| taken.processes())
    }

    fn ps_line(line: &str) -> Option<Process> {
        let mut words = line.split_whitespace();
        let (pid, ppid) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        if words.next()?.starts_with('Z') {
            return None;
        }
        let command = words.collect::<Vec<_>>().join(" ");
        Some(Process { pid, ppid, command })
    }

    pub fn has(&self, pid: u32) -> bool {
        self.0.iter().any(|one| one.pid == pid)
    }

    pub fn has_app_beside(&self, program: &Path, own: u32) -> bool {
        self.0
            .iter()
            .any(|one| one.pid != own && AppCommand::starts(&one.command, program))
    }

    pub fn ancestors(&self, pid: u32) -> Vec<u32> {
        Self::climb(pid, |pid| {
            self.0.iter().find(|one| one.pid == pid).map(|one| one.ppid)
        })
    }

    pub(crate) fn climb(pid: u32, parent: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
        let mut found = Vec::new();
        let mut at = pid;
        while let Some(up) = parent(at).filter(|up| *up != 0 && !found.contains(up)) {
            found.push(up);
            at = up;
        }
        found
    }
}

#[cfg(test)]
#[path = "tests/processes.rs"]
mod tests;
