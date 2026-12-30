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

    #[cfg(unix)]
    pub fn peer_pids(own: u32) -> Vec<u32> {
        let mut peers = Vec::new();
        for raw in [unsafe { libc::getpgid(0) }, unsafe { libc::getsid(0) }] {
            if let Ok(pid) = u32::try_from(raw) {
                if pid > 0 && pid != own && !peers.contains(&pid) {
                    peers.push(pid);
                }
            }
        }
        peers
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
        let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::zeroed();
        let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_bsdinfo>()).ok()?;
        unsafe {
            let got = libc::proc_pidinfo(
                pid.cast_signed(),
                libc::PROC_PIDTBSDINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            );
            (got == size).then(|| info.assume_init().pbi_ppid)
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
