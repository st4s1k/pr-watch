use std::path::Path;

use prw_core::git::{said, Git};
use prw_push::stopped::Stopped;

use crate::Error;

const MOST: usize = 100;

#[derive(Debug, PartialEq, Eq)]
pub enum Attempt {
    Clean,
    Stopped(Vec<String>),
}

impl Attempt {
    pub fn start(
        git: &dyn Git,
        folder: &Path,
        upstream: &str,
        since: Option<&str>,
    ) -> Result<Attempt, Error> {
        match git.rebase_onto(folder, upstream, since.map(String::from)) {
            Ok(()) => Ok(Attempt::Clean),
            Err(_) if Self::open(git, folder)? => Self::carry_on(git, folder),
            Err(why) => Err(Error::Git(said(why))),
        }
    }

    pub fn carry_on(git: &dyn Git, folder: &Path) -> Result<Attempt, Error> {
        for _ in 0..MOST {
            if !Self::open(git, folder)? {
                return Ok(Attempt::Clean);
            }
            let files = Stopped::at(folder, git).unmerged()?;
            if !files.is_empty() {
                return Ok(Attempt::Stopped(files));
            }
            if let Err(why) = git.rebase_continue(folder) {
                if Self::open(git, folder)? && Stopped::at(folder, git).unmerged()?.is_empty() {
                    return Err(Error::Git(said(why)));
                }
            }
        }
        Err(Error::NotEnded)
    }

    pub(crate) fn open(git: &dyn Git, folder: &Path) -> Result<bool, Error> {
        git.rebase_open(folder).map_err(|why| Error::Git(said(why)))
    }
}

#[cfg(test)]
#[path = "tests/attempt.rs"]
mod tests;
