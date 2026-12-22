use crate::processgroup::ProcessGroup;
use crate::runhome::RunHome;
use prw_processes::Processes;
use std::fs;
use std::path::{Path, PathBuf};

struct Leftover {
    name: String,
    owner: u32,
}

impl Leftover {
    fn named(name: String) -> Option<Leftover> {
        let pid = match name.strip_prefix("prw-sandbox-") {
            Some(rest) => {
                let (pid, count) = rest.split_once('-')?;
                count.parse::<u32>().ok()?;
                pid
            }
            None => name
                .strip_prefix("prw-alone-")
                .or_else(|| name.strip_prefix(RunHome::PREFIX))?,
        };
        let owner = pid.parse().ok()?;
        Some(Leftover { name, owner })
    }

    fn is_host(&self, command: &str) -> bool {
        let words: Vec<&str> = command.split_whitespace().take(4).collect();
        let [program, _, flag, state] = words[..] else {
            return false;
        };
        let is_host = Path::new(program)
            .file_name()
            .is_some_and(|file| file == "pr-watch-session" || file == "pr-watch-session.exe");
        let normalized = state.replace('\\', "/");
        is_host && flag == "--state-dir" && normalized.ends_with(&format!("/{}/state", self.name))
    }

    fn end_hosts(&self, running: &Processes) {
        for host in running.0.iter().filter(|one| self.is_host(&one.command)) {
            for program in running.0.iter().filter(|one| one.ppid == host.pid) {
                ProcessGroup(program.pid).kill();
            }
            ProcessGroup(host.pid).kill();
        }
    }
}

pub fn sweep(temp: &Path, read: impl FnOnce() -> Option<Processes>) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(temp) else {
        return Vec::new();
    };
    let found: Vec<Leftover> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Leftover::named(entry.file_name().to_string_lossy().into_owned()))
        .collect();
    let Some(running) = read() else {
        return Vec::new();
    };
    let mut swept = Vec::new();
    for leftover in found {
        if running.has(leftover.owner) {
            continue;
        }
        leftover.end_hosts(&running);
        let folder = temp.join(&leftover.name);
        if fs::remove_dir_all(&folder).is_ok() {
            swept.push(folder);
        }
    }
    swept
}
