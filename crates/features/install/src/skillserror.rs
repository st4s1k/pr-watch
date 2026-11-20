//! What installing, moving or merging the skills could not do.
use std::io;
use std::path::PathBuf;

use crate::ReleaseError;

/// Why a skill step stopped.
#[derive(Debug, thiserror::Error)]
pub enum SkillsError {
    #[error("your home folder is not known")]
    NoHome,
    #[error("{step}: {why}")]
    Io { step: &'static str, why: io::Error },
    #[error("{}: {why}", path.display())]
    File { path: PathBuf, why: io::Error },
    #[error("skill {name}: {step}: {why}")]
    Skill {
        name: String,
        step: String,
        why: io::Error,
    },
    #[error("Which skill?")]
    WhichSkill,
    #[error("Which file?")]
    WhichFile,
    #[error(transparent)]
    Release(#[from] ReleaseError),
}
