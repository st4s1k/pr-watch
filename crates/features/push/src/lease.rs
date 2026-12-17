use std::path::Path;

use prw_core::git::{said, Git};
use prw_types::CommitSha;

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leased {
    Pushed,
    Lost,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    Pushed,
    Lost,
    Refused(String),
}

impl Sent {
    pub fn send(
        git: &dyn Git,
        folder: &Path,
        branch: &str,
        read: &CommitSha,
    ) -> Result<Sent, Error> {
        match git.push_leased(folder, branch, read) {
            Ok(()) => Ok(Sent::Pushed),
            Err(why) => {
                let now = git
                    .remote_head(folder, branch)
                    .map_err(|why| Error::Git(said(why)))?;
                if now.as_ref() != Some(read) {
                    if let Some(remote) = now.as_ref() {
                        let local = git.head(folder).map_err(|why| Error::Git(said(why)))?;
                        if remote == &local {
                            return Ok(Sent::Pushed);
                        }
                    }
                    return Ok(Sent::Lost);
                }
                let unanswered = why.reach().unanswered();
                let words = said(why);
                if unanswered {
                    Err(Error::Git(words))
                } else {
                    Ok(Sent::Refused(words))
                }
            }
        }
    }
}

impl Leased {
    pub fn push(
        git: &dyn Git,
        folder: &Path,
        branch: &str,
        read: &CommitSha,
    ) -> Result<Leased, Error> {
        match Sent::send(git, folder, branch, read)? {
            Sent::Pushed => Ok(Leased::Pushed),
            Sent::Lost => Ok(Leased::Lost),
            Sent::Refused(words) => Err(Error::Refused(words)),
        }
    }
}

#[cfg(test)]
#[path = "tests/lease.rs"]
mod tests;
