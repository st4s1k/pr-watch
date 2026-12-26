use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::computer::Computer;

static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct SafeFile;

#[derive(Clone, Copy)]
enum WriteMode {
    Default,
    KeepExisting,
    Private,
}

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
        Self::write_inner(path, bytes, WriteMode::Default)
    }

    pub fn write_keeping_permissions(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        Self::write_inner(path, bytes, WriteMode::KeepExisting)
    }

    pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        Self::write_inner(path, bytes, WriteMode::Private)
    }

    pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(dir)
        }
    }

    fn write_inner(path: &Path, bytes: &[u8], mode: WriteMode) -> std::io::Result<()> {
        Self::place(path, |temp| {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            if matches!(mode, WriteMode::Private) {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(temp)?;
            #[cfg(unix)]
            if matches!(mode, WriteMode::Private) {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            if matches!(mode, WriteMode::KeepExisting) {
                if let Ok(meta) = fs::metadata(path) {
                    fs::set_permissions(temp, meta.permissions())?;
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
