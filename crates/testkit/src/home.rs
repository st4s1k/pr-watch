use std::path::{Path, PathBuf};

use prw_types::computer::Computer;

pub struct RealHome;

impl RealHome {
    #[cfg(unix)]
    pub fn path() -> Option<PathBuf> {
        use std::ffi::{CStr, OsStr};
        use std::os::unix::ffi::OsStrExt;

        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        let mut buffer = vec![0 as libc::c_char; 16 * 1024];
        let status = unsafe {
            libc::getpwuid_r(
                libc::getuid(),
                &raw mut entry,
                buffer.as_mut_ptr(),
                buffer.len(),
                &raw mut found,
            )
        };
        if status != 0 || found.is_null() || entry.pw_dir.is_null() {
            return None;
        }
        let dir = unsafe { CStr::from_ptr(entry.pw_dir) };
        Some(PathBuf::from(OsStr::from_bytes(dir.to_bytes())))
    }

    #[cfg(not(unix))]
    pub fn path() -> Option<PathBuf> {
        None
    }

    pub fn refuse_as_home() {
        if let Some(home) = Computer::user_dir() {
            Self::refuse(&home);
        }
    }

    pub fn refuse(home: &Path) {
        let Some(real) = Self::path() else {
            return;
        };
        let same = home == real
            || matches!(
                (
                    prw_types::hostpath::HostPath::canonical(home),
                    prw_types::hostpath::HostPath::canonical(&real),
                ),
                (Ok(a), Ok(b)) if a == b
            );
        assert!(
            !same,
            "this test run has the real home {} as its HOME: run it by `cargo nextest run`, whose setup gives each run a home of its own",
            real.display()
        );
    }
}
