use std::ops::Deref;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevHome(PathBuf);

impl DevHome {
    pub fn mac_for(home: &Path) -> DevHome {
        let named = std::env::var_os("PR_WATCH_DEV_HOME").filter(|dir| !dir.is_empty());
        DevHome(named.map_or_else(|| home.join(".pr-watch-dev"), PathBuf::from))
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
            return DevHome(tools.to_path_buf());
        }
        if !tools.join("../.git").is_dir() {
            return DevHome(tools.join("board-window/target/dev-home"));
        }
        let mac = Self::mac();
        if mac.join("state").exists() || !tools.join("state").exists() {
            mac
        } else {
            DevHome(tools.to_path_buf())
        }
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
