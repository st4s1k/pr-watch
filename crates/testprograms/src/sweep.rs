use crate::processgroup::ProcessGroup;
use crate::runhome::RunHome;
use prw_processes::{HostCommand, Processes};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn normalize_path(text: &str) -> String {
    let slash = text.replace('\\', "/");
    let stripped = slash.strip_prefix("//?/").unwrap_or(&slash);
    let trimmed = stripped.trim_end_matches('/');
    #[cfg(windows)]
    {
        trimmed.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        trimmed.to_string()
    }
}

fn normalized_variants(path: &Path) -> Vec<String> {
    let raw = normalize_path(&path.to_string_lossy());
    let mut variants = vec![raw.clone()];
    if let Ok(canon) = fs::canonicalize(path) {
        let canon = normalize_path(&canon.to_string_lossy());
        if canon != raw {
            variants.push(canon);
        }
    }
    variants
}

fn matches_state(host_state: &str, targets: &[String]) -> bool {
    let raw = normalize_path(host_state);
    if targets.iter().any(|target| target == &raw) {
        return true;
    }
    fs::canonicalize(host_state).is_ok_and(|canon| {
        let canon = normalize_path(&canon.to_string_lossy());
        targets.iter().any(|target| target == &canon)
    })
}

fn kill_tree(host_pid: u32, running: &Processes) {
    for one in &running.0 {
        if running.ancestors(one.pid).contains(&host_pid) {
            ProcessGroup(one.pid).kill();
        }
    }
    ProcessGroup(host_pid).kill();
}

pub fn end_hosts_for_state(state: &Path, running: &Processes) -> usize {
    let targets = normalized_variants(state);
    let mut ended = 0;
    for host in &running.0 {
        let Some(host_state) = HostCommand::read(&host.command).and_then(|cmd| cmd.state_dir)
        else {
            continue;
        };
        if matches_state(host_state, &targets) {
            kill_tree(host.pid, running);
            ended += 1;
        }
    }
    ended
}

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
    fn from_state_under(state: &str, temp_prefixes: &[String]) -> Option<Leftover> {
        let mut candidates = vec![normalize_path(state)];
        if let Ok(canon) = fs::canonicalize(state) {
            let canon = normalize_path(&canon.to_string_lossy());
            if canon != candidates[0] {
                candidates.push(canon);
            }
        }
        for candidate in &candidates {
            for prefix in temp_prefixes {
                let Some(rest) = candidate
                    .strip_prefix(prefix)
                    .and_then(|after| after.strip_prefix('/'))
                else {
                    continue;
                };
                let Some(folder) = rest.strip_suffix("/state") else {
                    continue;
                };
                if let Some(leftover) = Self::named(folder.to_string()) {
                    return Some(leftover);
                }
            }
        }
        None
    }
}

fn is_host_of(folder: &str, command: &str) -> bool {
    HostCommand::read(command)
        .and_then(|host| host.state_dir)
        .is_some_and(|state| {
            normalize_path(state).ends_with(&normalize_path(&format!("/{folder}/state")))
        })
}

fn end_hosts_of_tracking(folder: &str, running: &Processes, killed: &mut HashSet<u32>) {
    for host in running
        .0
        .iter()
        .filter(|one| is_host_of(folder, &one.command))
    {
        if killed.insert(host.pid) {
            kill_tree(host.pid, running);
        }
    }
}

pub fn end_hosts_of(folder: &str, running: &Processes) {
    let mut killed = HashSet::new();
    end_hosts_of_tracking(folder, running, &mut killed);
}

pub fn sweep(temp: &Path, read: impl FnOnce() -> Option<Processes>) -> Vec<PathBuf> {
    let found: Vec<Leftover> = fs::read_dir(temp)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Leftover::named(entry.file_name().to_string_lossy().into_owned()))
        .collect();
    let Some(running) = read() else {
        return Vec::new();
    };
    let mut killed = HashSet::new();
    let mut swept = Vec::new();
    for leftover in found {
        if running.has(leftover.owner) {
            continue;
        }
        end_hosts_of_tracking(&leftover.name, &running, &mut killed);
        let folder = temp.join(&leftover.name);
        if fs::remove_dir_all(&folder).is_ok() {
            swept.push(folder);
        }
    }
    let prefixes = normalized_variants(temp);
    for host in &running.0 {
        if killed.contains(&host.pid) {
            continue;
        }
        let Some(state) = HostCommand::read(&host.command).and_then(|cmd| cmd.state_dir) else {
            continue;
        };
        let Some(leftover) = Leftover::from_state_under(state, &prefixes) else {
            continue;
        };
        if !running.has(leftover.owner) && killed.insert(host.pid) {
            kill_tree(host.pid, &running);
        }
    }
    swept
}
