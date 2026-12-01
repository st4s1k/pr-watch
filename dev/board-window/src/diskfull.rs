use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const LOW_GB: f64 = 20.0;
const SIGNS: [&str; 2] = ["No space left on device", "errno=28"];
const LOOK: u64 = 120;

pub struct DiskFull;

impl DiskFull {
    pub fn in_log(log: &str) -> bool {
        SIGNS.iter().any(|sign| log.contains(sign))
    }

    pub fn words(free: f64) -> String {
        format!("disk full, main disk {free:.0} GB free")
    }

    pub fn wait(mut free_after: impl FnMut(u64) -> f64) {
        while free_after(LOOK) < LOW_GB {}
    }

    fn stat(at: &Path) -> Option<libc::statvfs> {
        let path = CString::new(at.as_os_str().as_bytes()).ok()?;
        let mut disk: libc::statvfs = unsafe { std::mem::zeroed() };
        (unsafe { libc::statvfs(path.as_ptr(), &mut disk) } == 0).then_some(disk)
    }

    pub fn gb(bytes: u64) -> f64 {
        Duration::from_nanos(bytes).as_secs_f64()
    }

    pub fn free_gb(at: &Path) -> f64 {
        Self::stat(at).map_or(100.0, |disk| {
            Self::gb(u64::from(disk.f_bavail) * disk.f_frsize)
        })
    }

    pub fn used_gb(at: &Path) -> f64 {
        Self::stat(at).map_or(0.0, |disk| {
            Self::gb(u64::from(disk.f_blocks.saturating_sub(disk.f_bfree)) * disk.f_frsize)
        })
    }

    pub fn main_free_gb() -> f64 {
        Self::free_gb(&PathBuf::from(std::env::var_os("HOME").unwrap_or_default()))
    }
}
