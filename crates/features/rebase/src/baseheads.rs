use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_push::rebasedfrom::RebasedFrom;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::PrNumber;

use crate::rebase::Rebase;
use crate::rebases::Rebases;

pub(crate) struct BaseHeads {
    old: Vec<String>,
    pub(crate) new: String,
    pub(crate) below: PrNumber,
}

impl BaseHeads {
    pub(crate) fn of(ctx: &Ctx, below: &Picture) -> Result<Self, Failure> {
        Ok(Self {
            old: RebasedFrom::heads(ctx.conn, &below.key)?,
            new: below.head_str().into(),
            below: below.key.parse::<PrKey>()?.number(),
        })
    }

    pub(crate) fn left_under(
        &self,
        rebases: Rebases<'_>,
        above: &Picture,
    ) -> Result<Option<String>, Failure> {
        if self.old.is_empty() {
            return Ok(None);
        }
        let (repo, _) = Rebase::repo_of(rebases.state_dir, &above.key, Some(rebases.host))?;
        let clone = rebases
            .checkouts()
            .clone_fetch(&repo, &[&above.branch])
            .map_err(usage)?;
        let holds = |sha: &str| rebases.git.is_ancestor(&clone, sha, above.head_str());
        if holds(&self.new) {
            return Ok(None);
        }
        Ok(RebasedFrom::stood_on(&self.old, holds).map(String::from))
    }
}
