use std::collections::HashMap;

use super::MainRunsSign;
use super::PrSign;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrNumber;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoProbe {
    pub main: String,
    pub main_sha: Option<CommitSha>,
    pub pushed_at: String,
    pub open: Vec<PrNumber>,
    pub main_runs: MainRunsSign,
    pub prs: HashMap<PrNumber, PrSign>,
    pub merged_tips: HashMap<PrNumber, Option<CommitSha>>,
}
