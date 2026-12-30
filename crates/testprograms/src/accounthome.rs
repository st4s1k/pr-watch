use std::path::PathBuf;

pub struct AccountHome;

impl AccountHome {
    #[cfg(unix)]
    pub fn path() -> Option<PathBuf> {
        use std::ffi::{CStr, OsStr};
        use std::os::unix::ffi::OsStrExt;

        let mut entry = std::mem::MaybeUninit::<libc::passwd>::zeroed();
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        let mut buffer = vec![0 as libc::c_char; 16 * 1024];
        let pw_dir = unsafe {
            let status = libc::getpwuid_r(
                libc::getuid(),
                entry.as_mut_ptr(),
                buffer.as_mut_ptr(),
                buffer.len(),
                &raw mut found,
            );
            if status != 0 || found.is_null() {
                return None;
            }
            entry.assume_init().pw_dir
        };
        if pw_dir.is_null() {
            return None;
        }
        let dir = unsafe { CStr::from_ptr(pw_dir) };
        Some(PathBuf::from(OsStr::from_bytes(dir.to_bytes())))
    }

    #[cfg(not(unix))]
    pub fn path() -> Option<PathBuf> {
        None
    }
}
