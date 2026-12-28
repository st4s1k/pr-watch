use crate::processgroup::ProcessGroup;
use crate::runhome::RunHome;
use prw_processes::{HostCommand, Processes};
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
}

fn is_host_of(folder: &str, command: &str) -> bool {
    HostCommand::read(command)
        .and_then(|host| host.state_dir)
        .is_some_and(|state| {
            state
                .replace('\\', "/")
                .ends_with(&format!("/{folder}/state"))
        })
}

pub fn end_hosts_of(folder: &str, running: &Processes) {
    for host in running
        .0
        .iter()
        .filter(|one| is_host_of(folder, &one.command))
    {
        for program in running.0.iter().filter(|one| one.ppid == host.pid) {
            ProcessGroup(program.pid).kill();
        }
        ProcessGroup(host.pid).kill();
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
        end_hosts_of(&leftover.name, &running);
        let folder = temp.join(&leftover.name);
        if fs::remove_dir_all(&folder).is_ok() {
            swept.push(folder);
        }
    }
    swept
}
