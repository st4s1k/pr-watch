use std::fmt;
use std::path::Path;

use super::{Failed, Files, Git};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlyHere {
    Change,
    Commit,
    Rebase,
}

impl OnlyHere {
    pub fn of(git: &dyn Git, folder: &Path) -> Result<Option<Self>, Failed> {
        if !git.files(folder, Files::Changed)?.is_empty() {
            return Ok(Some(Self::Change));
        }
        if git.unbranched(folder)? {
            return Ok(Some(Self::Commit));
        }
        Ok(git.rebase_open(folder)?.then_some(Self::Rebase))
    }
}

impl fmt::Display for OnlyHere {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Change => "it has a change",
            Self::Commit => "it has a commit on no branch",
            Self::Rebase => "a rebase in it is not finished",
        })
    }
}
