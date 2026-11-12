//! The merged PRs a check reads again: a branch is deleted on GitHub after the merge (by hand, or a rule of the repo),
//! and the Merged list says so only if it is read again. Only a PR still on the list, whose branch was there at the
//! last read and is not PR Watch's to delete, is worth a call.
use prw_core::state::State;
use prw_core::wire::Failure;
use prw_core::{clock, door, keep};
use prw_pr::engine::{Ctx, BRANCH_DELETED, MERGED_GONE, PR};
use prw_pr::pr::Pr;

/// The keys of the merged PRs to read again: on the list within `keep` seconds of `now`, with their branch there.
pub fn to_read_again(ctx: &Ctx, keep: i64, now: i64) -> Result<Vec<String>, Failure> {
    let mut keys = Vec::new();
    for kept in door::list(ctx.conn, ctx.reg, Some(PR))? {
        let on_the_list = Pr::parse(&kept.state) == Some(Pr::Merged)
            && now - clock::parse(&kept.since).unwrap_or(0) <= keep
            && keep::note_get(ctx.conn, MERGED_GONE, &kept.key)?.is_none()
            && keep::note_get(ctx.conn, BRANCH_DELETED, &kept.key)?.is_none();
        if on_the_list {
            let picture = ctx.picture(&kept.key)?;
            if picture.branch_there && !picture.fork {
                keys.push(kept.key);
            }
        }
    }
    Ok(keys)
}
