use std::path::{Path, PathBuf};

use crate::ReleaseError;

pub struct Release;

impl Release {
    pub fn folder() -> Result<PathBuf, ReleaseError> {
        if let Some(dir) = std::env::var_os("PRW_RELEASE_DIR").filter(|dir| !dir.is_empty()) {
            return Ok(PathBuf::from(dir));
        }
        let exe = std::env::current_exe().map_err(ReleaseError::OwnPlace)?;
        exe.ancestors()
            .find(|folder| Release::skills_in(folder).is_dir())
            .map(Path::to_path_buf)
            .ok_or(ReleaseError::NotFound)
    }

    pub fn skills_in(release: &Path) -> PathBuf {
        let prw = release.join("skills-prw");
        if prw.is_dir() {
            prw
        } else {
            release.join("skills")
        }
    }
}
