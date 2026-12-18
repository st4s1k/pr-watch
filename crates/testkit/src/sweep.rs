use crate::runhome::RunHome;
use crate::sandbox::kill_group;
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;

pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub command: String,
}

#[cfg(unix)]
pub fn processes() -> Option<Vec<Process>> {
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

#[cfg(windows)]
pub fn processes() -> Option<Vec<Process>> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = u32::try_from(size_of::<PROCESSENTRY32W>()).ok()?;
    let mut all = Vec::new();
    let mut ok = unsafe { Process32FirstW(snapshot, &raw mut entry) } != 0;
    while ok {
        let end = entry
            .szExeFile
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(entry.szExeFile.len());
        let command = String::from_utf16_lossy(&entry.szExeFile[..end]);
        all.push(Process {
            pid: entry.th32ProcessID,
            ppid: entry.th32ParentProcessID,
            command,
        });
        ok = unsafe { Process32NextW(snapshot, &raw mut entry) } != 0;
    }
    unsafe { CloseHandle(snapshot) };
    let own = std::process::id();
    all.iter().any(|one| one.pid == own).then_some(all)
}

#[cfg(not(any(unix, windows)))]
pub fn processes() -> Option<Vec<Process>> {
    None
}

#[cfg(unix)]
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
        None => name
            .strip_prefix("prw-alone-")
            .or_else(|| name.strip_prefix(RunHome::PREFIX))?,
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
        .is_some_and(|file| file == "pr-watch-session" || file == "pr-watch-session.exe");
    let normalized = state.replace('\\', "/");
    is_host && flag == "--state-dir" && normalized.ends_with(&format!("/{name}/state"))
}

fn end_hosts(name: &str, running: &[Process]) {
    for host in running.iter().filter(|one| hosts_in(&one.command, name)) {
        for program in running.iter().filter(|one| one.ppid == host.pid) {
            kill_group(u64::from(program.pid));
        }
        kill_group(u64::from(host.pid));
    }
}
