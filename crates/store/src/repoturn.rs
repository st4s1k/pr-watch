use std::path::{Path, PathBuf};

use prw_core::filelock::FileLock;
use prw_core::git::{Failed, Files, OwnWork};
use prw_types::hostpath::HostPath;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;

use crate::checkouts::{repo_said, Checkouts};
use crate::CheckoutsError;

pub struct RepoTurn<'a> {
    checkouts: Checkouts<'a>,
    repo: Repo,
    _alone: FileLock,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CleanDrop {
    Removed,
    Refused(String),
}

impl<'a> RepoTurn<'a> {
    pub(crate) fn new(checkouts: Checkouts<'a>, repo: Repo, alone: FileLock) -> Self {
        Self {
            checkouts,
            repo,
            _alone: alone,
        }
    }

    pub(crate) fn fetched(
        &self,
        tracking: &[String],
        reading: bool,
    ) -> Result<PathBuf, CheckoutsError> {
        self.checkouts.fetched_alone(&self.repo, tracking, reading)
    }

    pub fn ticket_place(&self, key: &TicketKey) -> PathBuf {
        self.checkouts.state.ticket_worktree(&self.repo.name, key)
    }

    pub fn for_ticket(&self, key: &TicketKey) -> Result<PathBuf, CheckoutsError> {
        let clone = self.fetched(&[], false)?;
        let place = self.ticket_place(key);
        if place.join(".git").exists() {
            return Ok(place);
        }
        let target = format!("origin/{}", self.checkouts.git.default_branch(&clone));
        self.checkouts
            .worktree_added(&self.repo, &clone, &place, &target)?;
        Ok(place)
    }

    pub fn drop_clean(&self, place: &Path) -> Result<CleanDrop, Failed> {
        let clone = self.checkouts.clone_dir(&self.repo);
        match self.checkouts.git.drop_clean_worktree(&clone, place) {
            Ok(()) => Ok(CleanDrop::Removed),
            Err(Failed::Said(why)) if self.is_whole(place)? => Ok(CleanDrop::Refused(why)),
            Err(failed) => Err(failed),
        }
    }

    pub fn finish_drop(&self, place: &Path) -> Result<Option<OwnWork>, CheckoutsError> {
        let own = self
            .left_in(place)
            .map_err(|why| repo_said(self.repo.name.as_str(), why))?;
        if own.is_none() {
            self.checkouts.drop_worktree(&self.repo, place)?;
        }
        Ok(own)
    }

    fn left_in(&self, place: &Path) -> Result<Option<OwnWork>, Failed> {
        let git = self.checkouts.git;
        if !self.is_listed(place)? {
            git.repair_worktrees(&self.checkouts.clone_dir(&self.repo))?;
            if !self.is_listed(place)? {
                return Ok(None);
            }
        }
        OwnWork::beside_deleted(git, place)
    }

    fn is_whole(&self, place: &Path) -> Result<bool, Failed> {
        Ok(self.is_listed(place)? && self.checkouts.git.files(place, Files::Deleted)?.is_empty())
    }

    fn is_listed(&self, place: &Path) -> Result<bool, Failed> {
        let clone = self.checkouts.clone_dir(&self.repo);
        let place = HostPath::canonical_or(place);
        Ok(self
            .checkouts
            .git
            .worktrees(&clone)?
            .iter()
            .any(|(at, _)| HostPath::canonical_or(at) == place))
    }
}

#[cfg(test)]
#[path = "tests/repoturn.rs"]
mod tests;
