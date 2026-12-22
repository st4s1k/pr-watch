use super::cicheck::{CiCheck, CiOutcome, RunCancelled};
use super::underway::CiStart;
use super::undoes::UndoesMain;
use super::Replayed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutEnd {
    Released,
    ScanStopped(String),
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReleaseState {
    Published,
    Unpublished,
    Unknown(String),
}

pub trait DraftRelease {
    fn release_state(&self, _version: &str) -> ReleaseState {
        ReleaseState::Published
    }
    fn resume_draft(&self, _version: &str) -> CutEnd {
        CutEnd::Failed
    }
}

pub trait HandRefusal {
    fn rebase_stopped(&self, _sha: &str) -> Option<String> {
        None
    }
    fn on_main(&self, _sha: &str) -> bool {
        false
    }
}

pub trait CloudChecks {
    fn cloud_checked(&self, sha: &str) -> bool;
    fn ci_start(&self, sha: &str, stop: &dyn Fn() -> bool) -> CiStart<'_>;
    fn ci_check(&self, sha: &str, stop: &dyn Fn() -> bool) -> Result<CiOutcome, RunCancelled> {
        CiCheck::finished(self.ci_start(sha, stop), stop)
    }
}

pub trait Git: DraftRelease + HandRefusal + CloudChecks {
    fn fetch(&self);
    fn main_head(&self) -> String;
    fn subject(&self, sha: &str) -> String;
    fn newest_tag(&self) -> String;
    fn changelog_at(&self, sha: &str) -> String;
    fn shipped_since(&self, sha: &str) -> Vec<String>;
    fn is_ancestor(&self, a: &str, b: &str) -> bool;
    fn replay(&self, sha: &str) -> Replayed;
    fn changed_in(&self, range: &str) -> Option<Vec<String>>;
    fn push(&self, sha: &str) -> bool;
    fn cut(&self, version: &str, sha: &str, behind: bool) -> CutEnd;
    fn tag_out(&self, version: &str) -> bool;
    fn undoes_main(&self, _sha: &str) -> UndoesMain {
        UndoesMain::default()
    }
}
