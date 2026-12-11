use std::path::{Path, PathBuf};

use crate::ReleaseError;

pub struct Release;

impl Release {
    pub fn folder() -> Result<PathBuf, ReleaseError> {
        if let Some(dir) = std::env::var_os("PRW_RELEASE_DIR").filter(|dir| !dir.is_empty()) {
            return Ok(PathBuf::from(dir));
        }
        let exe = std::env::current_exe().map_err(ReleaseError::OwnPlace)?;
        Release::folder_from(&exe)
    }

    pub fn folder_from(start: &Path) -> Result<PathBuf, ReleaseError> {
        for dir in start.ancestors() {
            let bundled = dir.join("Resources/pr-watch");
            if Release::skills_in(&bundled).is_dir() {
                return Ok(bundled);
            }
            if Release::skills_in(dir).is_dir() {
                return Ok(dir.to_path_buf());
            }
        }
        Err(ReleaseError::NotFound)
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

#[cfg(test)]
#[path = "tests/release.rs"]
mod tests;
