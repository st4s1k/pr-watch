// What target-sweep asks this Mac: the processes, the folder each works in, the free disk and the clock (a test stands in
// for them), and whether a folder is in use. Any error counts as in use: a cleanup once deleted a target/ while nextest
// ran there, because its check broke on a failed cd (2026-11-08).
use crate::error::IoAt;
use crate::reader::procs::{self, Proc};
use crate::Error;
use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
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
        procs::ps().map_err(Error::Part)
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

/// This process and the ones that started it: they name the folder only to sweep it
fn mine(table: &[Proc]) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut pid = std::process::id().to_string();
    while found.insert(pid.clone()) {
        let Some(parent) = table.iter().find(|p| p.pid == pid).map(|p| p.ppid.clone()) else { break };
        pid = parent;
    }
    found
}

/// What runs now, read once: each other process's command and the folder each works in; none when a read failed
pub struct Busy(Option<(Vec<String>, Vec<PathBuf>)>);

pub fn busy(w: &dyn World) -> Busy {
    let (Ok(table), Ok(cwds)) = (w.procs(), w.cwds()) else { return Busy(None) };
    let mine = mine(&table);
    let commands = table.into_iter().filter(|p| !mine.contains(&p.pid)).map(|p| p.command).collect();
    Busy(Some((commands, cwds.into_iter().filter(|(pid, _)| !mine.contains(pid)).map(|(_, cwd)| cwd).collect())))
}

impl Busy {
    /// Whether a process works in <folder> or names it in its command; true on any error
    pub fn holds(&self, folder: &Path) -> bool {
        let (Some((commands, cwds)), Ok(real)) = (&self.0, folder.canonicalize()) else { return true };
        if fs::read_dir(&real).is_err() {
            return true;
        }
        let names = [folder.display().to_string(), real.display().to_string()];
        commands.iter().any(|c| names.iter().any(|n| c.contains(n.as_str()))) || cwds.iter().any(|cwd| cwd.starts_with(&real) || cwd.starts_with(folder))
    }
}

/// The same for one folder, read now
pub fn in_use(w: &dyn World, folder: &Path) -> bool {
    busy(w).holds(folder)
}
