use std::ffi::OsString;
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

    pub fn create_dir_if_missing(dir: &Path) -> std::io::Result<bool> {
        if dir.is_dir() {
            return Ok(false);
        }
        let clean: PathBuf = dir.components().collect();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            if let Some(parent) = clean.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(parent)?;
            }
            match fs::DirBuilder::new().mode(0o700).create(&clean) {
                Ok(()) => Ok(true),
                Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists && clean.is_dir() => {
                    Ok(false)
                }
                Err(why) => Err(why),
            }
        }
        #[cfg(not(unix))]
        {
            if let Some(parent) = clean.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent)?;
            }
            match fs::create_dir(&clean) {
                Ok(()) => Ok(true),
                Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists && clean.is_dir() => {
                    Ok(false)
                }
                Err(why) => Err(why),
            }
        }
    }

    pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
            Self::set_private_dir_mode(dir)
        }
        #[cfg(windows)]
        {
            if Self::create_dir_if_missing(dir)? {
                Self::set_private_dir_mode(dir)?;
            }
            Ok(())
        }
        #[cfg(all(not(unix), not(windows)))]
        {
            fs::create_dir_all(dir)
        }
    }

    pub fn set_private_file_mode(path: &Path) -> std::io::Result<()> {
        Self::set_private_mode(path, false)
    }

    pub fn set_private_dir_mode(dir: &Path) -> std::io::Result<()> {
        Self::set_private_mode(dir, true)
    }

    fn set_private_mode(path: &Path, directory: bool) -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = if directory { 0o700 } else { 0o600 };
            fs::set_permissions(path, fs::Permissions::from_mode(mode))
        }
        #[cfg(windows)]
        {
            Self::set_owner_only_acl(path, directory)
        }
        #[cfg(all(not(unix), not(windows)))]
        {
            let _ = (path, directory);
            Ok(())
        }
    }

    pub fn windows_acl_args(path: &Path, owner: &str, directory: bool) -> Vec<OsString> {
        let grant = if directory {
            format!("{owner}:(OI)(CI)(F)")
        } else {
            format!("{owner}:(F)")
        };
        vec![
            path.as_os_str().to_os_string(),
            OsString::from("/inheritance:r"),
            OsString::from("/grant:r"),
            OsString::from(grant),
        ]
    }

    #[cfg(windows)]
    fn windows_owner() -> std::io::Result<String> {
        let user = std::env::var("USERNAME")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| std::io::Error::other("USERNAME is not set for Windows ACL"))?;
        let domain = std::env::var("USERDOMAIN")
            .ok()
            .filter(|value| !value.trim().is_empty());
        Ok(match domain {
            Some(domain) => format!("{domain}\\{user}"),
            None => user,
        })
    }

    #[cfg(windows)]
    pub fn set_owner_only_acl(path: &Path, directory: bool) -> std::io::Result<()> {
        use std::io::Read;
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let owner = Self::windows_owner()?;
        let mut child = Command::new("icacls")
            .args(Self::windows_acl_args(path, &owner, directory))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "icacls timed out",
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        if status.success() {
            Ok(())
        } else {
            let why = match child.stderr.take() {
                Some(mut stderr) => {
                    let mut err = Vec::new();
                    match stderr.read_to_end(&mut err) {
                        Ok(_) => String::from_utf8_lossy(&err).trim().to_string(),
                        Err(read_err) => read_err.to_string(),
                    }
                }
                None => String::new(),
            };
            Err(std::io::Error::other(format!("icacls failed: {why}")))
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
            #[cfg(windows)]
            if matches!(mode, WriteMode::Private) {
                Self::set_owner_only_acl(temp, false)?;
            }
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
