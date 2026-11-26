use std::path::PathBuf;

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

    pub fn cores() -> usize {
        std::thread::available_parallelism().map_or(1, usize::from)
    }

    pub fn loaded() -> bool {
        Self::load() > 2.0 * Self::cores() as f64
    }

    pub fn alive(pid: u32) -> bool {
        #[cfg(unix)]
        {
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
