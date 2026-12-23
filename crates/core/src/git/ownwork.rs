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
        Self::commit(git, folder)
    }

    pub fn beside_deleted(git: &dyn Git, folder: &Path) -> Result<Option<Self>, Failed> {
        if !git.files(folder, Files::Staged)?.is_empty()
            || !git.files(folder, Files::Unmerged)?.is_empty()
        {
            return Ok(Some(Self::Change));
        }
        Self::ignore_again(git, folder)?;
        let changed = git.files(folder, Files::Changed)?;
        if changed.len() > git.files(folder, Files::Deleted)?.len() {
            return Ok(Some(Self::Change));
        }
        Self::commit(git, folder)
    }

    fn ignore_again(git: &dyn Git, folder: &Path) -> Result<(), Failed> {
        let ignores: Vec<String> = git
            .files(folder, Files::Deleted)?
            .into_iter()
            .filter(|path| Path::new(path).ends_with(".gitignore"))
            .collect();
        if ignores.is_empty() {
            return Ok(());
        }
        git.restore(folder, &ignores)
    }

    fn commit(git: &dyn Git, folder: &Path) -> Result<Option<Self>, Failed> {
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
