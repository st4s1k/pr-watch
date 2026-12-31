#[cfg(any(windows, test))]
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(any(windows, test))]
use std::sync::Mutex;
#[cfg(windows)]
use std::sync::OnceLock;

use crate::computer::Computer;
use crate::hostpath::HostPath;

static SEQ: AtomicU64 = AtomicU64::new(0);
#[cfg(windows)]
static HARDENED_DIRS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
#[cfg(windows)]
static HARDENED_FILES: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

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

    pub fn open_private_append(path: &Path) -> std::io::Result<fs::File> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .custom_flags(nix::libc::O_NOFOLLOW)
                .open(path)?;
            let meta = file.metadata()?;
            if !meta.file_type().is_file() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "refusing non-regular file for private append",
                ));
            }
            if meta.permissions().mode() & 0o7_777 != 0o600 {
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }
            Ok(file)
        }
        #[cfg(windows)]
        {
            let hardened = HARDENED_FILES.get_or_init(|| Mutex::new(HashSet::new()));
            Self::open_staged_private_append(path, hardened, |target| {
                Self::set_owner_only_acl(target, false)
            })
        }
        #[cfg(all(not(unix), not(windows)))]
        {
            OpenOptions::new().create(true).append(true).open(path)
        }
    }

    #[cfg(any(windows, test))]
    fn harden_file_once(
        target: &Path,
        hardened: &Mutex<HashSet<PathBuf>>,
        harden: &mut impl FnMut(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let real = HostPath::canonical(target)?;
        let already = hardened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&real);
        if !already {
            harden(&real)?;
            hardened
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(real);
        }
        Ok(())
    }

    #[cfg(any(windows, test))]
    fn open_staged_private_append(
        path: &Path,
        hardened: &Mutex<HashSet<PathBuf>>,
        mut harden: impl FnMut(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<fs::File> {
        match fs::symlink_metadata(path) {
            Ok(meta) => {
                if !meta.file_type().is_file() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "refusing non-regular file for private append",
                    ));
                }
                Self::harden_file_once(path, hardened, &mut harden)?;
                OpenOptions::new().append(true).open(path)
            }
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                let temp = Self::temp_path(path);
                let created = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&temp)?;
                drop(created);
                if let Err(why) = harden(&temp) {
                    Self::remove_temp(&temp);
                    return Err(why);
                }
                let linked = fs::hard_link(&temp, path);
                Self::remove_temp(&temp);
                match linked {
                    Ok(()) => {
                        let real = HostPath::canonical(path)?;
                        hardened
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .insert(real);
                        OpenOptions::new().append(true).open(path)
                    }
                    Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => {
                        let meta = fs::symlink_metadata(path)?;
                        if !meta.file_type().is_file() {
                            return Err(std::io::Error::new(
                                std::io::ErrorKind::InvalidInput,
                                "refusing non-regular file for private append",
                            ));
                        }
                        Self::harden_file_once(path, hardened, &mut harden)?;
                        OpenOptions::new().append(true).open(path)
                    }
                    Err(why) => Err(why),
                }
            }
            Err(why) => Err(why),
        }
    }

    pub fn create_missing_dirs(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
        let clean: PathBuf = dir.components().collect();
        let mut missing = Vec::new();
        let mut cur = clean.as_path();
        while !cur.as_os_str().is_empty() && !cur.is_dir() {
            missing.push(cur.to_path_buf());
            match cur.parent() {
                Some(parent) if parent != cur => cur = parent,
                _ => break,
            }
        }
        missing.reverse();
        let mut created = Vec::with_capacity(missing.len());
        for path in missing {
            #[cfg(unix)]
            let res = {
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new().mode(0o700).create(&path)
            };
            #[cfg(not(unix))]
            let res = fs::create_dir(&path);
            match res {
                Ok(()) => created.push(path),
                Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists && path.is_dir() => {}
                Err(why) => return Err(why),
            }
        }
        Ok(created)
    }

    #[cfg(any(windows, test))]
    fn harden_paths_once(
        hardened: &Mutex<HashSet<PathBuf>>,
        created: &[PathBuf],
        target: &Path,
        skip: Option<&Path>,
        mut harden: impl FnMut(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<usize> {
        let mut count = 0;
        for path in created {
            let real = HostPath::canonical(path)?;
            if skip == Some(real.as_path()) {
                continue;
            }
            harden(&real)?;
            hardened
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(real);
            count += 1;
        }
        if created.last().map(PathBuf::as_path) != Some(target) {
            let real = HostPath::canonical(target)?;
            if skip != Some(real.as_path()) {
                let already = hardened
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .contains(&real);
                if !already {
                    harden(&real)?;
                    hardened
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(real);
                    count += 1;
                }
            }
        }
        Ok(count)
    }

    pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
        let temp = HostPath::canonical_or(&std::env::temp_dir());
        Self::create_private_dir_except(dir, Some(&temp)).map(|_| ())
    }

    pub fn create_private_dir_except(dir: &Path, skip: Option<&Path>) -> std::io::Result<usize> {
        let clean: PathBuf = dir.components().collect();
        let created = Self::create_missing_dirs(&clean)?;
        Self::harden_created_dirs(&created, &clean, skip)
    }

    #[cfg(unix)]
    fn harden_created_dirs(
        created: &[PathBuf],
        clean: &Path,
        skip: Option<&Path>,
    ) -> std::io::Result<usize> {
        use std::os::unix::fs::PermissionsExt;
        let mut count = 0;
        let extra = (created.last().map(PathBuf::as_path) != Some(clean)).then_some(clean);
        for path in created.iter().map(PathBuf::as_path).chain(extra) {
            let real = HostPath::canonical(path)?;
            if skip == Some(real.as_path()) {
                continue;
            }
            if fs::metadata(&real)?.permissions().mode() & 0o7_777 != 0o700 {
                Self::set_private_dir_mode(&real)?;
                count += 1;
            }
        }
        Ok(count)
    }

    #[cfg(windows)]
    fn harden_created_dirs(
        created: &[PathBuf],
        clean: &Path,
        skip: Option<&Path>,
    ) -> std::io::Result<usize> {
        let hardened = HARDENED_DIRS.get_or_init(|| Mutex::new(HashSet::new()));
        Self::harden_paths_once(hardened, created, clean, skip, Self::set_private_dir_mode)
    }

    #[cfg(all(not(unix), not(windows)))]
    fn harden_created_dirs(
        _created: &[PathBuf],
        _clean: &Path,
        _skip: Option<&Path>,
    ) -> std::io::Result<usize> {
        Ok(0)
    }

    pub fn set_private_file_mode(path: &Path) -> std::io::Result<()> {
        Self::set_private_mode(path, false)
    }

    pub fn set_private_dir_mode(dir: &Path) -> std::io::Result<()> {
        Self::set_private_mode(dir, true)
    }

    #[cfg(unix)]
    fn set_private_mode(path: &Path, directory: bool) -> std::io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let mode = if directory { 0o700 } else { 0o600 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
    }

    #[cfg(windows)]
    fn set_private_mode(path: &Path, directory: bool) -> std::io::Result<()> {
        Self::set_owner_only_acl(path, directory)
    }

    #[cfg(all(not(unix), not(windows)))]
    fn set_private_mode(_path: &Path, _directory: bool) -> std::io::Result<()> {
        Ok(())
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
                if let Err(why) = child.kill() {
                    if why.kind() != std::io::ErrorKind::InvalidInput {
                        eprintln!("safefile: killing timed-out icacls failed: {why}");
                    }
                }
                if let Err(why) = child.wait() {
                    eprintln!("safefile: waiting for timed-out icacls failed: {why}");
                }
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
        let private = matches!(mode, WriteMode::Private);
        Self::place_with_mode(path, private, |temp| {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            if private {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(temp)?;
            #[cfg(unix)]
            if private {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            #[cfg(windows)]
            if private {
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
        Self::place_with_mode(path, false, make)
    }

    fn place_with_mode(
        path: &Path,
        private: bool,
        make: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            if private {
                let created = Self::create_missing_dirs(parent)?;
                if !created.is_empty() {
                    let clean: PathBuf = parent.components().collect();
                    let temp = HostPath::canonical_or(&std::env::temp_dir());
                    Self::harden_created_dirs(&created, &clean, Some(&temp))?;
                }
            } else {
                fs::create_dir_all(parent)?;
            }
        }
        let temp = Self::temp_path(path);
        let result = make(&temp).and_then(|()| fs::rename(&temp, path));
        if result.is_err() {
            Self::remove_temp(&temp);
        } else {
            Self::sweep_dead_temps(path);
        }
        result
    }

    fn remove_temp_error(why: &std::io::Error) -> Option<String> {
        if why.kind() == std::io::ErrorKind::NotFound {
            return None;
        }
        Some(format!("safefile: removing temp file failed: {why}"))
    }

    fn remove_temp(path: &Path) {
        if let Err(why) = fs::remove_file(path) {
            if let Some(message) = Self::remove_temp_error(&why) {
                eprintln!("{message}");
            }
        }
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
                Self::remove_temp(&entry.path());
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/safefile.rs"]
mod tests;
