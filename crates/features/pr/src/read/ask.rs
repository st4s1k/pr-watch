use std::time::Duration;

use prw_core::process::Failed;
use prw_core::prreads::PrReads;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;

use super::query::Query;

pub(super) enum Ask {
    Open,
    Batch(Vec<PrNumber>),
    Tip(String),
    Compare { tip: String, head: String },
}

impl Ask {
    pub fn of(&self, reads: &dyn PrReads, repo: &Repo, left: Duration) -> Result<String, Failed> {
        match self {
            Ask::Open => reads.open_numbers(repo, left),
            Ask::Batch(numbers) => reads.pr_batch(repo, &Query::of(numbers).text(), left),
            Ask::Tip(branch) => reads.branch_tip(repo, branch, left),
            Ask::Compare { tip, head } => reads.compare_heads(repo, tip, head, left),
        }
    }
}
