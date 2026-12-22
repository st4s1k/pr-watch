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

    #[cfg(target_os = "macos")]
    fn parent(pid: u32) -> Option<u32> {
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_bsdinfo>()).ok()?;
        let got = unsafe {
            libc::proc_pidinfo(
                pid.cast_signed(),
                libc::PROC_PIDTBSDINFO,
                0,
                std::ptr::from_mut(&mut info).cast(),
                size,
            )
        };
        (got == size).then_some(info.pbi_ppid)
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
