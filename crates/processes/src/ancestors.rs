#![cfg_attr(windows, allow(unsafe_code))]
#![cfg_attr(not(windows), forbid(unsafe_code))]

use crate::processes::Processes;

pub struct Ancestors;

impl Ancestors {
    #[cfg(windows)]
    pub fn of(pid: u32) -> Vec<u32> {
        Processes::snapshot()
            .map(|all| all.ancestors(pid))
            .unwrap_or_default()
    }

    #[cfg(not(windows))]
    pub fn of(pid: u32) -> Vec<u32> {
        Processes::climb(pid, Self::parent)
    }

    #[cfg(any(target_os = "linux", test))]
    pub(crate) fn peer_pids_from_proc_stat(own: u32, stat: &str) -> Vec<u32> {
        let Some((_, after_name)) = stat.rsplit_once(')') else {
            return Vec::new();
        };
        let mut fields = after_name.split_whitespace();
        let pgrp = fields.nth(2);
        let session = fields.next();
        let mut peers = Vec::new();
        for raw in [pgrp, session].into_iter().flatten() {
            if let Ok(pid) = raw.parse::<u32>() {
                if pid > 0 && pid != own && !peers.contains(&pid) {
                    peers.push(pid);
                }
            }
        }
        peers
    }

    #[cfg(unix)]
    pub fn peer_pids(own: u32) -> Vec<u32> {
        #[cfg(target_os = "linux")]
        {
            std::fs::read_to_string("/proc/self/stat")
                .map(|stat| Self::peer_pids_from_proc_stat(own, &stat))
                .unwrap_or_default()
        }
        #[cfg(not(target_os = "linux"))]
        {
            let mut candidates = Vec::new();
            for raw in [
                rustix::process::getpgid(None),
                rustix::process::getsid(None),
            ]
            .into_iter()
            .flatten()
            {
                if let Ok(pid) = u32::try_from(raw.as_raw_nonzero().get()) {
                    candidates.push(pid);
                }
            }
            #[cfg(target_os = "macos")]
            candidates.extend(crate::responsible::Responsible::of(own));
            let mut peers = Vec::new();
            for pid in candidates {
                if pid > 0 && pid != own && !peers.contains(&pid) {
                    peers.push(pid);
                }
            }
            peers
        }
    }

    #[cfg(windows)]
    pub fn peer_pids(own: u32) -> Vec<u32> {
        use windows_sys::Win32::System::Console::GetConsoleProcessList;

        let mut list = vec![0u32; 64];
        let mut count = unsafe {
            GetConsoleProcessList(list.as_mut_ptr(), u32::try_from(list.len()).unwrap_or(64))
        };
        if count == 0 {
            return Vec::new();
        }
        if usize::try_from(count).is_ok_and(|needed| needed > list.len()) {
            let Ok(needed) = usize::try_from(count) else {
                return Vec::new();
            };
            list.resize(needed, 0);
            count = unsafe { GetConsoleProcessList(list.as_mut_ptr(), count) };
            if count == 0 {
                return Vec::new();
            }
        }
        let filled = usize::try_from(count).unwrap_or(0).min(list.len());
        let mut peers = Vec::new();
        for pid in list.into_iter().take(filled) {
            if pid > 0 && pid != own && !peers.contains(&pid) {
                peers.push(pid);
            }
        }
        peers
    }

    #[cfg(not(any(unix, windows)))]
    pub fn peer_pids(_own: u32) -> Vec<u32> {
        Vec::new()
    }

    #[cfg(target_os = "macos")]
    fn parent(pid: u32) -> Option<u32> {
        match proc_pidinfo::proc_pidinfo::<proc_pidinfo::ProcBSDInfo>(proc_pidinfo::Pid(pid)) {
            Ok(Some(info)) => Some(info.pbi_ppid.0),
            Ok(None) | Err(_) => None,
        }
    }

    #[cfg(target_os = "linux")]
    fn parent(pid: u32) -> Option<u32> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let (_, after_name) = stat.rsplit_once(')')?;
        after_name.split_whitespace().nth(1)?.parse().ok()
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    fn parent(_pid: u32) -> Option<u32> {
        None
    }
}

#[cfg(test)]
#[path = "tests/ancestors.rs"]
mod tests;
