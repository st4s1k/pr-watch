use std::ffi::OsStr;
use std::ops::Deref;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevHome(PathBuf);

impl DevHome {
    pub fn new(path: PathBuf) -> DevHome {
        DevHome(path)
    }

    pub fn at(home: &Path, named: Option<&OsStr>) -> DevHome {
        let named = named.filter(|dir| !dir.is_empty());
        Self::guard(DevHome(
            named.map_or_else(|| home.join(".pr-watch-dev"), PathBuf::from),
        ))
    }

    pub fn mac_for(home: &Path) -> DevHome {
        Self::at(home, std::env::var_os("PR_WATCH_DEV_HOME").as_deref())
    }

    pub fn mac() -> DevHome {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        Self::mac_for(&home)
    }

    pub fn of(tools: impl AsRef<Path>) -> DevHome {
        let tools = tools.as_ref();
        if !tools.join("board-window/Cargo.toml").is_file() {
            return Self::guard(DevHome(tools.to_path_buf()));
        }
        if !tools.join("../.git").is_dir() {
            return Self::guard(DevHome(tools.join("board-window/target/dev-home")));
        }
        let mac = Self::mac();
        if mac.join("state").exists() || !tools.join("state").exists() {
            mac
        } else {
            Self::guard(DevHome(tools.to_path_buf()))
        }
    }

    #[cfg(unix)]
    pub fn real_user_home() -> Option<PathBuf> {
        use std::ffi::CStr;
        use std::os::unix::ffi::OsStrExt;
        let bytes = unsafe {
            let entry = libc::getpwuid(libc::getuid());
            if entry.is_null() || (*entry).pw_dir.is_null() {
                return None;
            }
            CStr::from_ptr((*entry).pw_dir).to_bytes().to_vec()
        };
        Some(PathBuf::from(OsStr::from_bytes(&bytes)))
    }

    #[cfg(not(unix))]
    pub fn real_user_home() -> Option<PathBuf> {
        None
    }

    pub(crate) fn in_test() -> bool {
        let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        cfg!(test) || set("NEXTEST_RUN_ID") || set(crate::testhome::TestHome::MARKER)
    }

    fn is_real(path: &Path, real: &Path) -> bool {
        if path == real || path.starts_with(real) {
            return true;
        }
        match (std::fs::canonicalize(path), std::fs::canonicalize(real)) {
            (Ok(left), Ok(right)) => left == right || left.starts_with(&right),
            _ => false,
        }
    }

    pub fn guard_path(path: &Path) {
        if Self::in_test() {
            if let Some(real_home) = Self::real_user_home() {
                let real = real_home.join(".pr-watch-dev");
                assert!(
                    !Self::is_real(path, &real),
                    "test resolved real dev home: {}",
                    path.display()
                );
            }
        }
    }

    fn guard(home: DevHome) -> DevHome {
        Self::guard_path(&home.0);
        home
    }

    pub fn save_tools(&self, tools: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.0)?;
        let path = std::fs::canonicalize(tools).unwrap_or_else(|_| tools.to_path_buf());
        std::fs::write(self.0.join("tools"), format!("{}\n", path.display()))
    }

    pub fn saved_tools(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.0.join("tools")).ok()?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        let path = PathBuf::from(trimmed);
        path.is_dir().then_some(path)
    }
}

impl Deref for DevHome {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for DevHome {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}
