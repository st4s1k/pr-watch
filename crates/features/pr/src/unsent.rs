//! What a PR leaves unsent when it ends (Merged or Closed): replies not posted, staged fixes, the push note and the
//! notes of a reply that got no answer. Nothing can still be posted to it, so nothing is kept.
use prw_core::wire::Failure;
use prw_core::{door, keep};

use crate::engine::{Ctx, PR, PUSH_NOTE, PUSH_NOTE_DUE, REPLY_UNSURE};

/// Forget what `key` has unsent.
pub fn forget(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
    keep::Replies::on(ctx.conn).drop_unposted(key)?;
    keep::clear_staged(ctx.conn, key)?;
    keep::note_del(ctx.conn, PUSH_NOTE, key)?;
    keep::note_del(ctx.conn, PUSH_NOTE_DUE, key)?;
    keep::note_del_under(ctx.conn, REPLY_UNSURE, &format!("{key}/"))
}

/// The same for the PRs that ended before the move did it.
pub fn sweep(ctx: &mut Ctx) -> Result<(), Failure> {
    let table = ctx
        .reg
        .table(PR)
        .ok_or_else(|| prw_core::wire::usage("no table pr"))?;
    let mut keys = keep::keys_with_unsent(ctx.conn)?;
    keys.extend(
        keep::notes(ctx.conn, PUSH_NOTE)?
            .into_iter()
            .map(|(key, _)| key),
    );
    keys.sort();
    keys.dedup();
    for key in keys {
        let ended = door::read(ctx.conn, PR, &key)?
            .and_then(|kept| table.state(&kept.state).map(|state| state.end))
            .unwrap_or(false);
        if ended {
            forget(ctx, &key)?;
        }
    }
    Ok(())
}
