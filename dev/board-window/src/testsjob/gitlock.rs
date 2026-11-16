// The test checkout's index.lock, read and removed for real (`checkout` in mod.rs decides): its age, and whether a git still
// holds it (lsof: a process has it open, or a git process works in the folder). When lsof cannot say, it reads as held: the lock
// is never removed blind. Twin of runner/ts/gitlock.mjs, which is gone, without its /proc read for a Linux with no lsof.
use super::Lock;
use crate::queue::Queue;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

/// The folder's index.lock (a worktree's is in its main repo's .git/worktrees)
pub fn lock_of(q: &Queue, folder: &Path) -> PathBuf {
    let named = q.branch.run(folder, &["rev-parse", "--git-path", "index.lock"], "").stdout.trim().to_string();
    folder.join(if named.is_empty() { ".git/index.lock" } else { &named })
}

/// What lsof printed; none when it did not run
fn lsof(args: &[&str]) -> Option<String> {
    let program = ["/usr/sbin/lsof", "/usr/bin/lsof"].into_iter().find(|path| Path::new(path).exists())?;
    let out = Command::new(program).args(args).stdin(Stdio::null()).output().ok()?;
    out.status.code().is_some_and(|code| code <= 1).then(|| String::from_utf8_lossy(&out.stdout).to_string()) // 1: nothing found
}

/// A process has `lock` open, or a git process works in `folder` or below it
fn held(folder: &Path, lock: &Path) -> bool {
    let (Some(open), Some(cwds)) = (lsof(&["-t", &lock.display().to_string()]), lsof(&["-a", "-c", "/^git$/", "-d", "cwd", "-Fn"])) else { return true };
    let real = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    !open.trim().is_empty() || cwds.lines().filter_map(|line| line.strip_prefix('n')).any(|dir| Path::new(dir).starts_with(&real))
}

/// `folder`'s index.lock: its minutes and whether a git holds it; none when there is none
pub fn index_lock(q: &Queue, folder: &Path) -> Option<Lock> {
    let lock = lock_of(q, folder);
    let made = fs::metadata(&lock).and_then(|file| file.modified()).ok()?;
    let minutes = SystemTime::now().duration_since(made).map_or(0, |age| (age.as_secs() / 60) as i64);
    Some(Lock { minutes, held: held(folder, &lock) })
}

pub fn unlock(q: &Queue, folder: &Path) {
    let _ = fs::remove_file(lock_of(q, folder));
}
