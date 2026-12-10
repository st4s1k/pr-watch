use super::remotepr::RemotePr;
use super::Keyed;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrNumber;

#[derive(Debug, Default)]
pub struct PrBatch {
    pub main: String,
    pub main_sha: Option<CommitSha>,
    pub prs: Vec<Keyed<PrNumber, RemotePr>>,
}

impl PrBatch {
    pub const SIZE: usize = 10;
}
