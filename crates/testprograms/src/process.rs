use std::process::Command;
#[cfg(windows)]
use std::process::Stdio;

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

pub fn kill_group(pid: u64) {
    #[cfg(unix)]
    if let Some(group) = libc::pid_t::try_from(pid).ok().filter(|group| *group > 1) {
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
