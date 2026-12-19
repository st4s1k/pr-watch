use std::path::Path;

use prw_core::git::{said, Git};
use prw_types::CommitSha;

use crate::rules::lease::{LeaseFailure, LeaseRule};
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
            Ok(()) => LeaseRule::classify_push(None, None, None, read),
            Err(why) => {
                let remote = git
                    .remote_head(folder, branch)
                    .map_err(|why| Error::Git(said(why)))?;
                let local = if remote.as_ref().is_some_and(|now| now != read) {
                    Some(git.head(folder).map_err(|why| Error::Git(said(why)))?)
                } else {
                    None
                };
                let failure = LeaseFailure {
                    unanswered: why.reach().unanswered(),
                    words: said(why),
                };
                LeaseRule::classify_push(Some(&failure), remote.as_ref(), local.as_ref(), read)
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
        LeaseRule::to_leased(Sent::send(git, folder, branch, read)?)
    }
}

#[cfg(test)]
#[path = "tests/lease.rs"]
mod tests;
