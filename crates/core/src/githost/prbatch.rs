use super::remotepr::RemotePr;
use super::Keyed;
use prw_types::prkey::PrNumber;

#[derive(Debug, Default)]
pub struct PrBatch {
    pub main: String,
    pub prs: Vec<Keyed<PrNumber, RemotePr>>,
}

impl PrBatch {
    pub const SIZE: usize = 10;
}
