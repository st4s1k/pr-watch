use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::computer::Computer;

static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct SafeFile;

pub struct Temp<'a> {
    pub of: &'a str,
    pub pid: u32,
}

impl SafeFile {
    pub fn temp(name: &str) -> Option<Temp<'_>> {
        let (of, rest) = name.strip_prefix('.')?.rsplit_once(".tmp.")?;
        let (pid, seq) = rest.split_once('.')?;
        seq.parse::<u64>().ok()?;
        Some(Temp {
            of,
            pid: pid.parse().ok()?,
        })
    }

    fn temp_path(path: &Path) -> PathBuf {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_name = format!(".{name}.tmp.{}.{seq}", std::process::id());
        match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join(temp_name),
            _ => PathBuf::from(temp_name),
        }
    }

    pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        Self::write_inner(path, bytes, false, false)
    }

    pub fn write_keeping_permissions(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        Self::write_inner(path, bytes, true, false)
    }

    pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        Self::write_inner(path, bytes, true, true)
    }

    fn write_inner(
        path: &Path,
        bytes: &[u8],
        keep_permissions: bool,
        private_if_new: bool,
    ) -> std::io::Result<()> {
        Self::place(path, |temp| {
            let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            if keep_permissions {
                if let Ok(meta) = fs::metadata(path) {
                    fs::set_permissions(temp, meta.permissions())?;
                } else if private_if_new {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(temp, fs::Permissions::from_mode(0o600))?;
                    }
                }
            }
            Ok(())
        })
    }

    pub fn place(
        path: &Path,
        make: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let temp = Self::temp_path(path);
        let result = make(&temp).and_then(|()| fs::rename(&temp, path));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        } else {
            Self::sweep_dead_temps(path);
        }
        result
    }

    fn sweep_dead_temps(path: &Path) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        let parent = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        let Ok(entries) = fs::read_dir(parent) else {
            return;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(temp) = file_name.to_str().and_then(Self::temp) else {
                continue;
            };
            if temp.of == name && !Computer::alive(temp.pid) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/safefile.rs"]
mod tests;
