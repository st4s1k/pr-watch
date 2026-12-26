use num_traits::ToPrimitive;
use std::path::PathBuf;
use std::time::Duration;

use crate::hostpath::HostPath;
use crate::System;

pub struct Computer;

impl Computer {
    pub fn load() -> f64 {
        if let Some(fixed) = std::env::var("PRW_LOAD")
            .ok()
            .and_then(|text| text.parse().ok())
        {
            return fixed;
        }
        load_average()
    }

    #[cfg(unix)]
    pub fn user_id() -> u32 {
        unsafe { libc::getuid() }
    }

    #[cfg(not(unix))]
    pub fn user_id() -> u32 {
        0
    }

    pub fn user_dir() -> Option<PathBuf> {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::home_dir)
    }

    pub fn expand_home(text: &str) -> PathBuf {
        HostPath::expand_home(System::current(), text, Self::user_dir().as_deref())
    }

    pub fn cores() -> usize {
        std::thread::available_parallelism().map_or(1, usize::from)
    }

    pub fn loaded() -> bool {
        Self::load() > 2.0 * Self::cores().to_f64().unwrap_or_default()
    }

    pub fn busy_at(load: f64, cores: usize) -> bool {
        load > cores.to_f64().unwrap_or_default()
    }

    pub fn own_cpu() -> Option<Duration> {
        #[cfg(unix)]
        {
            cpu_used(libc::RUSAGE_SELF)
        }
        #[cfg(not(unix))]
        {
            None
        }
    }

    pub fn thread_cpu() -> Option<Duration> {
        #[cfg(unix)]
        {
            thread_cpu_used()
        }
        #[cfg(not(unix))]
        {
            None
        }
    }

    pub fn thread_cpu_since(began: Option<Duration>) -> Option<Duration> {
        began
            .zip(Self::thread_cpu())
            .map(|(began, now)| now.saturating_sub(began))
    }

    pub fn child_cpu() -> Option<Duration> {
        #[cfg(unix)]
        {
            cpu_used(libc::RUSAGE_CHILDREN)
        }
        #[cfg(not(unix))]
        {
            None
        }
    }

    pub fn own_footprint() -> Option<u64> {
        footprint_bytes()
    }

    pub fn alive(pid: u32) -> bool {
        #[cfg(unix)]
        {
            let Some(pid) = i32::try_from(pid).ok().filter(|&p| p > 0) else {
                return false;
            };
            let found = unsafe { libc::kill(pid, 0) };
            found == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
        }
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, WAIT_TIMEOUT};
            use windows_sys::Win32::System::Threading::{
                OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
                PROCESS_SYNCHRONIZE,
            };

            if pid == 0 {
                return false;
            }
            let handle = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                    0,
                    pid,
                )
            };
            if handle.is_null() {
                return std::io::Error::last_os_error().raw_os_error()
                    == i32::try_from(ERROR_ACCESS_DENIED).ok();
            }
            let status = unsafe { WaitForSingleObject(handle, 0) };
            unsafe { CloseHandle(handle) };
            status == WAIT_TIMEOUT
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = pid;
            true
        }
    }
}

#[cfg(unix)]
fn cpu_used(who: libc::c_int) -> Option<Duration> {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    let got = unsafe { libc::getrusage(who, &raw mut usage) };
    let spent = |time: libc::timeval| {
        Duration::new(
            u64::try_from(time.tv_sec).unwrap_or_default(),
            u32::try_from(time.tv_usec)
                .unwrap_or_default()
                .saturating_mul(1000),
        )
    };
    (got == 0).then(|| spent(usage.ru_utime) + spent(usage.ru_stime))
}

#[cfg(unix)]
fn thread_cpu_used() -> Option<Duration> {
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    let got = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut time) };
    (got == 0).then(|| {
        Duration::new(
            u64::try_from(time.tv_sec).unwrap_or_default(),
            u32::try_from(time.tv_nsec).unwrap_or_default(),
        )
    })
}

#[cfg(target_os = "macos")]
fn footprint_bytes() -> Option<u64> {
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let got = unsafe {
        libc::proc_pid_rusage(
            std::process::id().cast_signed(),
            libc::RUSAGE_INFO_V2,
            std::ptr::from_mut(&mut info).cast(),
        )
    };
    (got == 0).then_some(info.ri_phys_footprint)
}

#[cfg(target_os = "linux")]
fn footprint_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib = |name: &str| {
        status.lines().find_map(|line| {
            line.strip_prefix(name)?
                .trim()
                .strip_suffix("kB")?
                .trim()
                .parse::<u64>()
                .ok()
        })
    };
    Some((kib("RssAnon:")? + kib("VmSwap:").unwrap_or_default()) * 1024)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn footprint_bytes() -> Option<u64> {
    None
}

#[cfg(unix)]
fn load_average() -> f64 {
    let mut one = [0f64; 1];
    let got = unsafe { libc::getloadavg(one.as_mut_ptr(), 1) };
    if got < 1 {
        0.0
    } else {
        one[0]
    }
}

#[cfg(not(unix))]
fn load_average() -> f64 {
    0.0
}

#[cfg(test)]
#[path = "tests/computer.rs"]
mod tests;
