use std::ops::Deref;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevHome(PathBuf);

impl DevHome {
    pub fn of(tools: impl AsRef<Path>) -> DevHome {
        let tools = tools.as_ref();
        let in_clone = tools.join("../.git").is_dir();
        let named = std::env::var_os("PR_WATCH_DEV_HOME").filter(|dir| !dir.is_empty());
        match named {
            Some(dir) if in_clone => DevHome(PathBuf::from(dir)),
            _ => DevHome(tools.to_path_buf()),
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
