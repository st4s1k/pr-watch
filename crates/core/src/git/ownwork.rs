use std::fmt;
use std::path::Path;

use super::{Failed, Files, Git};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnWork {
    Change,
    Commit,
}

impl OwnWork {
    pub fn of(git: &dyn Git, folder: &Path) -> Result<Option<Self>, Failed> {
        if !git.files(folder, Files::Changed)?.is_empty() {
            return Ok(Some(Self::Change));
        }
        Ok(git.unpushed(folder)?.then_some(Self::Commit))
    }
}

impl fmt::Display for OwnWork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Change => "it has a change",
            Self::Commit => "it has a commit on no remote branch",
        })
    }
}
