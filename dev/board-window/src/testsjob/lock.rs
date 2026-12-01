use crate::queue::Queue;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lock {
    pub minutes: i64,
    pub held: bool,
}

impl Lock {
    pub fn of(q: &Queue, folder: &Path) -> Option<Lock> {
        let lock = Self::path(q, folder);
        let made = fs::metadata(&lock).and_then(|file| file.modified()).ok()?;
        let minutes = SystemTime::now()
            .duration_since(made)
            .map_or(0, |age| (age.as_secs() / 60).cast_signed());
        Some(Lock {
            minutes,
            held: Self::held(folder, &lock),
        })
    }

    pub fn remove(q: &Queue, folder: &Path) {
        let _ = fs::remove_file(Self::path(q, folder));
    }

    fn path(q: &Queue, folder: &Path) -> PathBuf {
        let named = q
            .branch
            .run(folder, &["rev-parse", "--git-path", "index.lock"], "")
            .stdout
            .trim()
            .to_string();
        folder.join(if named.is_empty() {
            ".git/index.lock"
        } else {
            &named
        })
    }

    fn lsof(args: &[&str]) -> Option<String> {
        let program = ["/usr/sbin/lsof", "/usr/bin/lsof"]
            .into_iter()
            .find(|path| Path::new(path).exists())?;
        let out = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .ok()?;
        out.status
            .code()
            .is_some_and(|code| code <= 1)
            .then(|| String::from_utf8_lossy(&out.stdout).to_string())
    }

    fn held(folder: &Path, lock: &Path) -> bool {
        let (Some(open), Some(cwds)) = (
            Self::lsof(&["-t", &lock.display().to_string()]),
            Self::lsof(&["-a", "-c", "/^git$/", "-d", "cwd", "-Fn"]),
        ) else {
            return true;
        };
        let real = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        !open.trim().is_empty()
            || cwds
                .lines()
                .filter_map(|line| line.strip_prefix('n'))
                .any(|dir| Path::new(dir).starts_with(&real))
    }
}
