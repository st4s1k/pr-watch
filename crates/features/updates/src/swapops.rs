use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use prw_core::log;
use prw_types::clock;

use crate::appswap::Refusal;

pub(crate) fn log_remove_err(path: &Path, what: &str, result: std::io::Result<()>) {
    if let Err(why) = result {
        if why.kind() != std::io::ErrorKind::NotFound {
            log::action(&format!("removing {what} {}: {why}", path.display()));
        }
    }
}

pub(crate) fn remove_dir_logged(path: &Path, what: &str) {
    log_remove_err(path, what, fs::remove_dir_all(path));
}

pub(crate) const OLD_PREFIX: &str = ".prw-old-";
const WRITE_PROBE_PREFIX: &str = ".prw-write-check-";

pub enum Exchange {
    #[cfg(unix)]
    Swapped,
    Unsupported,
}

pub trait SwapOps {
    fn exchange(&self, target: &Path, fresh: &Path) -> Result<Exchange, std::io::Error>;
    fn rename(&self, from: &Path, to: &Path) -> Result<(), std::io::Error>;
    fn remove_entry(&self, path: &Path) -> Result<(), std::io::Error>;
    fn check_writable(&self, dir: &Path) -> Result<(), std::io::Error>;
}

pub struct RealSwapOps;

pub const REAL_OPS: RealSwapOps = RealSwapOps;

impl SwapOps for RealSwapOps {
    #[cfg(unix)]
    fn exchange(&self, target: &Path, fresh: &Path) -> Result<Exchange, std::io::Error> {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        use rustix::io::Errno;

        match renameat_with(CWD, target, CWD, fresh, RenameFlags::EXCHANGE) {
            Ok(()) => Ok(Exchange::Swapped),
            Err(err)
                if err == Errno::INVAL
                    || err == Errno::OPNOTSUPP
                    || err == Errno::NOTSUP
                    || err == Errno::NOSYS =>
            {
                Ok(Exchange::Unsupported)
            }
            Err(err) => Err(std::io::Error::from(err)),
        }
    }

    #[cfg(not(unix))]
    fn exchange(&self, _target: &Path, _fresh: &Path) -> Result<Exchange, std::io::Error> {
        Ok(Exchange::Unsupported)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        fs::rename(from, to)
    }

    fn remove_entry(&self, path: &Path) -> Result<(), std::io::Error> {
        if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        }
    }

    fn check_writable(&self, dir: &Path) -> Result<(), std::io::Error> {
        let probe = dir.join(format!(
            "{WRITE_PROBE_PREFIX}{}-{}",
            std::process::id(),
            clock::now()
        ));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)?;
        drop(file);
        log_remove_err(&probe, "write probe", fs::remove_file(&probe));
        Ok(())
    }
}

struct Moved {
    from: PathBuf,
    to: PathBuf,
}

pub(crate) struct WinSwap<'a> {
    pub ops: &'a dyn SwapOps,
    pub stamp: i64,
}

impl WinSwap<'_> {
    pub(crate) fn swap(&self, target: &Path, fresh: &Path) -> Result<(), Refusal> {
        let names = Self::ordered_entries(target, fresh);
        let mut moved = Vec::new();
        for name in names {
            if let Err(why) = self.swap_entry(target, fresh, &name, &mut moved) {
                for step in moved.into_iter().rev() {
                    if let Err(rollback) = self.ops.rename(&step.to, &step.from) {
                        log::action(&format!(
                            "rolling back swap {} -> {}: {rollback}",
                            step.to.display(),
                            step.from.display()
                        ));
                    }
                }
                return Err(Refusal::new(
                    "swap",
                    format!("{} is not changed: {why}", target.display()),
                ));
            }
        }
        Self::sweep_old(target);
        Ok(())
    }

    fn ordered_entries(target: &Path, fresh: &Path) -> Vec<String> {
        let mut set = BTreeSet::new();
        for dir in [target, fresh] {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with(OLD_PREFIX) && !name.starts_with(WRITE_PROBE_PREFIX) {
                    set.insert(name);
                }
            }
        }
        let has_exe = set.remove("pr-watch-app.exe");
        let has_version = set.remove("VERSION");
        let mut ordered: Vec<String> = set.into_iter().collect();
        if has_exe {
            ordered.push("pr-watch-app.exe".into());
        }
        if has_version {
            ordered.push("VERSION".into());
        }
        ordered
    }

    fn swap_entry(
        &self,
        target_dir: &Path,
        fresh_dir: &Path,
        name: &str,
        moved: &mut Vec<Moved>,
    ) -> Result<(), std::io::Error> {
        let old_path = target_dir.join(name);
        let new_path = fresh_dir.join(name);
        let aside = target_dir.join(format!("{OLD_PREFIX}{}-{name}", self.stamp));
        if old_path.exists() {
            match self.ops.rename(&old_path, &aside) {
                Ok(()) => {
                    moved.push(Moved {
                        from: old_path.clone(),
                        to: aside,
                    });
                }
                Err(_) if old_path.is_dir() && new_path.is_dir() => {
                    let children = Self::ordered_entries(&old_path, &new_path);
                    for child in children {
                        self.swap_entry(&old_path, &new_path, &child, moved)?;
                    }
                    return Ok(());
                }
                Err(why) => return Err(why),
            }
        }
        if new_path.exists() {
            self.ops.rename(&new_path, &old_path)?;
            moved.push(Moved {
                from: new_path,
                to: old_path,
            });
        }
        Ok(())
    }

    pub(crate) fn sweep_old(app: &Path) {
        for dir in [app.to_path_buf(), app.join("bin")] {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                if entry.file_name().to_string_lossy().starts_with(OLD_PREFIX) {
                    let path = entry.path();
                    let removed = if path.is_dir() {
                        fs::remove_dir_all(&path)
                    } else {
                        fs::remove_file(&path)
                    };
                    log_remove_err(&path, "old update entry", removed);
                }
            }
        }
    }
}
