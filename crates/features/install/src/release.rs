//! The release's own folder: where the skills and the ticket board's marketplace ship. `PRW_RELEASE_DIR` first (tests),
//! else the first folder above prw that holds skills; skills-prw/ when the release has it, else skills/.
use std::path::{Path, PathBuf};

use crate::ReleaseError;

/// The release's own folder.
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

    /// The skills the release ships: skills-prw/ when it is there, else skills/.
    pub fn skills_in(release: &Path) -> PathBuf {
        let prw = release.join("skills-prw");
        if prw.is_dir() {
            prw
        } else {
            release.join("skills")
        }
    }
}
