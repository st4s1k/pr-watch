use std::path::Path;

use prw_core::git::{said, Git};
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
    old_below: Result<Vec<String>, Failure>,
    branch: String,
    pub(crate) new: String,
    pub(crate) below: PrNumber,
}

impl BaseHeads {
    pub(crate) fn of(ctx: &Ctx, base: &Picture) -> Result<Self, Failure> {
        Ok(Self {
            old: RebasedFrom::heads(ctx.conn, &base.key)?,
            old_below: Self::old_below(ctx, base),
            branch: base.branch.clone(),
            new: base.head_str().into(),
            below: base.key.parse::<PrKey>()?.number(),
        })
    }

    fn old_below(ctx: &Ctx, base: &Picture) -> Result<Vec<String>, Failure> {
        let mut heads = Vec::new();
        let mut walked = vec![base.key.clone()];
        let mut next = Rebase::base_of(ctx, base)?;
        while let Some((key, below)) = next.filter(|(key, _)| !walked.contains(key)) {
            heads.extend(RebasedFrom::heads(ctx.conn, &key)?);
            next = Rebase::base_of(ctx, &below)?;
            walked.push(key);
        }
        Ok(heads)
    }

    pub(crate) fn stood_on(
        &self,
        git: &dyn Git,
        folder: &Path,
        above: &str,
        base: &str,
    ) -> Result<Option<String>, Failure> {
        for old in &self.old {
            if Self::holds(git, folder, above, old)? {
                return Ok(Some(old.clone()));
            }
        }
        for old in self.old_below.as_ref().map_err(Clone::clone)? {
            if Self::holds(git, folder, above, old)? && !Self::holds(git, folder, base, old)? {
                return Ok(Some(old.clone()));
            }
        }
        Ok(None)
    }

    fn holds(git: &dyn Git, folder: &Path, head: &str, old: &str) -> Result<bool, Failure> {
        match git.merge_base(folder, old, head) {
            Ok(shared) => Ok(shared.as_str() == old),
            Err(why) if why.reach().unanswered() => Err(usage(format!(
                "git could not say whether {} is under {}: {}",
                Rebase::short(old),
                Rebase::short(head),
                said(why)
            ))),
            Err(_) => Ok(false),
        }
    }

    fn none_kept(&self) -> bool {
        self.old.is_empty() && self.old_below.as_ref().is_ok_and(Vec::is_empty)
    }

    pub(crate) fn left_under(
        &self,
        rebases: Rebases<'_>,
        above: &Picture,
    ) -> Result<Option<String>, Failure> {
        if self.none_kept() {
            return Ok(None);
        }
        let (repo, _) = Rebase::repo_of(rebases.state_dir, &above.key, Some(rebases.host))?;
        let clone = rebases
            .checkouts()
            .clone_fetch(&repo, &[&above.branch, &self.branch])
            .map_err(usage)?;
        if Self::holds(rebases.git, &clone, above.head_str(), &self.new)? {
            return Ok(None);
        }
        let base = format!("refs/remotes/origin/{}", self.branch);
        self.stood_on(rebases.git, &clone, above.head_str(), &base)
    }
}
