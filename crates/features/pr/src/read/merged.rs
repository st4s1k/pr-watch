//! The merged PRs a check reads again: a branch is deleted on GitHub after the merge (by hand, or a rule of the repo),
//! and the Merged list says so only if it is read again. Only a PR still on the list, whose branch was there at the
//! last read and is not PR Watch's to delete, is worth a call.
use crate::engine::{Ctx, BRANCH_DELETED, MERGED_GONE, PR};
use crate::pr::Pr;
use prw_core::state::State;
use prw_core::wire::Failure;
use prw_core::{clock, door, keep};

impl Ctx<'_> {
    /// The keys of the merged PRs to read again: on the list within `keep` seconds of now, with their branch there.
    pub fn merged_to_read_again(&self, keep: i64) -> Result<Vec<String>, Failure> {
        let mut keys = Vec::new();
        for kept in door::list(self.conn, self.reg, Some(PR))? {
            let on_the_list = Pr::parse(&kept.state) == Some(Pr::Merged)
                && self.now - clock::parse(&kept.since).unwrap_or(0) <= keep
                && keep::note_get(self.conn, MERGED_GONE, &kept.key)?.is_none()
                && keep::note_get(self.conn, BRANCH_DELETED, &kept.key)?.is_none();
            if on_the_list {
                let picture = self.picture(&kept.key)?;
                if picture.branch_there && !picture.fork {
                    keys.push(kept.key);
                }
            }
        }
        Ok(keys)
    }
}
