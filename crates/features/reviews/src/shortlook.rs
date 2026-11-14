//! The short passes' look at each check: every open PR of someone else that has no pass in line gets the first kind that
//! is due for it, once for each cause (the conflict at this head, these failing checks at this head). The working hours
//! and the day's limit hold a queued pass at its start (`Start::holds_for`), like any other.

use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::pictures::open_keys;

use crate::act::Act;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::rules::Rules;
use crate::short;

pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
    let rules = Rules::read(state_dir);
    for key in open_keys(ctx)? {
        if !Act::reviewable(ctx, &key)
            || matches!(
                ReviewPass::of(&key).state(ctx)?.as_deref(),
                Some("queued" | "running" | "paused")
            )
        {
            continue;
        }
        let picture = ctx.picture(&key)?;
        for kind in &short::KINDS {
            let Some(due) = short::wanted(state_dir, &rules, (kind, &picture)) else {
                continue;
            };
            if short::done(ctx.conn, kind, &key, &due) {
                continue;
            }
            ReviewPass::of(&key).queue_short(ctx, &short::note(kind, &due))?;
            Entry {
                at: ctx.now,
                lines: picture.size,
                short: true,
                ..Entry::default()
            }
            .put(ctx.conn, &key)?;
            short::mark_done(ctx, kind, &key, &due)?;
            log::action(&format!("{key}: a {} goes in line", kind.noun));
            break;
        }
    }
    Ok(())
}
