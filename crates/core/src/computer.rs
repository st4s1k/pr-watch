//! The computer: how loaded it is and whether a process lives. `PRW_LOAD` stands in for the load in tests.
use std::path::PathBuf;

pub struct Computer;

impl Computer {
    /// The 1-minute load average; 0 where the system has none (Windows).
    pub fn load() -> f64 {
        if let Some(fixed) = std::env::var("PRW_LOAD")
            .ok()
            .and_then(|text| text.parse().ok())
        {
            return fixed;
        }
        load_average()
    }

    /// The user's id on this system: launchd's domain for the user is `gui/<id>`. 0 where the system has none.
    #[cfg(unix)]
    pub fn user_id() -> u32 {
        // SAFETY: getuid takes no argument and cannot fail.
        unsafe { libc::getuid() }
    }

    #[cfg(not(unix))]
    pub fn user_id() -> u32 {
        0
    }

    /// Your own home folder (not the state folder): `HOME`, else `USERPROFILE`, else the system's answer.
    pub fn user_dir() -> Option<PathBuf> {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::home_dir)
    }

    /// How many cores the computer has; 1 when unknown.
    pub fn cores() -> usize {
        std::thread::available_parallelism().map_or(1, usize::from)
    }

    /// The computer is busy: the load is above twice the cores.
    pub fn loaded() -> bool {
        Self::load() > 2.0 * Self::cores() as f64
    }

    /// True when process `pid` runs (on Windows every mark counts until its limit passes).
    pub fn alive(pid: u32) -> bool {
        #[cfg(unix)]
        {
            // SAFETY: signal 0 only asks whether the process exists.
            let found = unsafe { libc::kill(pid as libc::pid_t, 0) };
            found == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
        }
        #[cfg(not(unix))]
        {
            let _ = pid;
            true
        }
    }
}

#[cfg(unix)]
fn load_average() -> f64 {
    let mut one = [0f64; 1];
    // SAFETY: getloadavg fills at most the one slot we give it.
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
