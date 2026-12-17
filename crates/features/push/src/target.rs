use prw_core::githost::{GitHost, PrState};
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::PrNumber;

pub struct Target<'a> {
    pub reads: &'a dyn GitHost,
    pub repo: &'a Repo,
    pub number: PrNumber,
}

impl Target<'_> {
    pub(crate) fn still_open(reads: &dyn GitHost, repo: &Repo, pr: &PrKey) -> Result<(), Failure> {
        let target = Target {
            reads,
            repo,
            number: pr.number(),
        };
        match target.ended() {
            Some(why) => Err(refused(format!("{pr}: {why}"))),
            None => Ok(()),
        }
    }

    pub fn ended(&self) -> Option<&'static str> {
        match self.reads.state(self.repo, self.number) {
            PrState::Merged { .. } => Some("nothing is pushed: it was merged on GitHub meanwhile"),
            PrState::Closed => Some("nothing is pushed: it was closed on GitHub meanwhile"),
            PrState::Open | PrState::Unknown => None,
        }
    }
}
