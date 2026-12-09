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
        (unsafe { libc::statvfs(path.as_ptr(), &raw mut disk) } == 0).then_some(disk)
    }

    pub fn gb(bytes: u64) -> f64 {
        Duration::from_nanos(bytes).as_secs_f64()
    }

    #[cfg_attr(not(target_os = "macos"), allow(clippy::useless_conversion))]
    pub fn free_gb(at: &Path) -> f64 {
        Self::stat(at).map_or(100.0, |disk| {
            Self::gb(u64::from(disk.f_bavail) * disk.f_frsize)
        })
    }

    pub fn used_gb(at: &Path) -> f64 {
        Self::volume_used(at).map_or(0.0, Self::gb)
    }

    #[cfg(not(target_os = "macos"))]
    fn volume_used(at: &Path) -> Option<u64> {
        Self::stat(at).map(|disk| (disk.f_blocks - disk.f_bfree) * disk.f_frsize)
    }

    #[cfg(target_os = "macos")]
    fn volume_used(at: &Path) -> Option<u64> {
        #[repr(C, packed(4))]
        struct Answer {
            length: u32,
            used: u64,
        }
        let path = CString::new(at.as_os_str().as_bytes()).ok()?;
        let mut asked: libc::attrlist = unsafe { std::mem::zeroed() };
        asked.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
        asked.volattr = libc::ATTR_VOL_INFO | libc::ATTR_VOL_SPACEUSED;
        let mut answer = Answer { length: 0, used: 0 };
        let status = unsafe {
            libc::getattrlist(
                path.as_ptr(),
                std::ptr::from_mut(&mut asked).cast(),
                std::ptr::from_mut(&mut answer).cast(),
                std::mem::size_of::<Answer>(),
                0,
            )
        };
        (status == 0).then_some(answer.used)
    }

    pub fn main_free_gb() -> f64 {
        Self::free_gb(&PathBuf::from(std::env::var_os("HOME").unwrap_or_default()))
    }
}
