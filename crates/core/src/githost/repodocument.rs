use super::{MainRuns, PrBatch};
use prw_types::prkey::PrNumber;

#[derive(Debug, Default)]
pub struct RepoDocument {
    pub open: Vec<PrNumber>,
    pub batch: PrBatch,
    pub branches: Vec<String>,
    pub main_runs: MainRuns,
}
