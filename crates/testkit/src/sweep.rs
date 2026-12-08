use crate::sandbox::kill_group;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub command: String,
}

pub fn processes() -> Option<Vec<Process>> {
    if !cfg!(unix) {
        return None;
    }
    let output = Command::new("ps")
        .args(["-axwwo", "pid=,ppid=,stat=,command="])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let all: Vec<Process> = text.lines().filter_map(process).collect();
    let own = std::process::id();
    all.iter().any(|one| one.pid == own).then_some(all)
}

fn process(line: &str) -> Option<Process> {
    let mut words = line.split_whitespace();
    let (pid, ppid) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    if words.next()?.starts_with('Z') {
        return None;
    }
    let command = words.collect::<Vec<_>>().join(" ");
    Some(Process { pid, ppid, command })
}

fn owner(name: &str) -> Option<u32> {
    let pid = match name.strip_prefix("prw-sandbox-") {
        Some(rest) => {
            let (pid, count) = rest.split_once('-')?;
            count.parse::<u32>().ok()?;
            pid
        }
        None => name.strip_prefix("prw-alone-")?,
    };
    pid.parse().ok()
}

pub fn sweep(temp: &Path, processes: impl FnOnce() -> Option<Vec<Process>>) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(temp) else {
        return Vec::new();
    };
    let found: Vec<(String, u32)> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            owner(&name).map(|pid| (name, pid))
        })
        .collect();
    let Some(running) = processes() else {
        return Vec::new();
    };
    let mut swept = Vec::new();
    for (name, pid) in found {
        if running.iter().any(|one| one.pid == pid) {
            continue;
        }
        end_hosts(&name, &running);
        let folder = temp.join(&name);
        if fs::remove_dir_all(&folder).is_ok() {
            swept.push(folder);
        }
    }
    swept
}

fn hosts_in(command: &str, name: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().take(4).collect();
    let [program, _, flag, state] = words[..] else {
        return false;
    };
    let is_host = Path::new(program)
        .file_name()
        .is_some_and(|file| file == "pr-watch-session");
    is_host && flag == "--state-dir" && state.ends_with(&format!("/{name}/state"))
}

fn end_hosts(name: &str, running: &[Process]) {
    for host in running.iter().filter(|one| hosts_in(&one.command, name)) {
        for program in running.iter().filter(|one| one.ppid == host.pid) {
            kill_group(u64::from(program.pid));
        }
        kill_group(u64::from(host.pid));
    }
}
