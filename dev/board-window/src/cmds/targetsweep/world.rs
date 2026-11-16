// What target-sweep asks this Mac: the processes, the folder each works in, the free disk and the clock (a test stands in
// for them).
use crate::error::IoAt;
use crate::reader::procs::{self, Proc};
use crate::Error;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

pub trait World {
    fn procs(&self) -> Result<Vec<Proc>, Error>;
    /// Each process's pid and the folder it works in
    fn cwds(&self) -> Result<Vec<(String, PathBuf)>, Error>;
    /// The free disk where <at> is, in GB; an error counts as 100 GB
    fn free_gb(&self, at: &Path) -> f64;
    fn now(&self) -> SystemTime;
}

pub struct Real;

impl World for Real {
    fn procs(&self) -> Result<Vec<Proc>, Error> {
        procs::ps()
    }

    fn cwds(&self) -> Result<Vec<(String, PathBuf)>, Error> {
        let out = Command::new("lsof").args(["-a", "-d", "cwd", "-Fpn"]).output().at("lsof")?;
        if !out.status.success() {
            return Err(Error::Failed(format!("lsof: {}", out.status)));
        }
        let (mut found, mut pid) = (vec![], "");
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        for line in said.lines() {
            if let Some(p) = line.strip_prefix('p') {
                pid = p;
            } else if let Some(path) = line.strip_prefix('n') {
                found.push((pid.to_string(), PathBuf::from(path)));
            }
        }
        Ok(found)
    }

    fn free_gb(&self, at: &Path) -> f64 {
        let Ok(path) = CString::new(at.as_os_str().as_bytes()) else { return 100.0 };
        let mut disk: libc::statvfs = unsafe { std::mem::zeroed() }; // plain numbers: all zero is a valid value
        if unsafe { libc::statvfs(path.as_ptr(), &mut disk) } != 0 {
            return 100.0;
        }
        disk.f_bavail as f64 * disk.f_frsize as f64 / 1e9
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}
