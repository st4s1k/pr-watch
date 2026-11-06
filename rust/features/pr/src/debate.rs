//! The debate of a finding between your session and the review. Each later answer of your session is a round; the
//! review gives its verdict (`prw review settle`, in prw-reviews). The third round without agreement, or a position
//! said again, goes to you (state "your call", its why on the card): nobody answers it until you pick.
use prw_core::keep;
use prw_core::wire::Failure;

use crate::engine::Ctx;
use crate::items::{self, SAID};

/// Rounds without agreement before the finding goes to you.
pub const ROUNDS: u32 = 3;
/// The note of the rounds a debate had (key: `<pr>/<item>`).
const ROUNDS_KEPT: &str = "rounds";

fn rounds(ctx: &Ctx, at: &str) -> u32 {
    keep::note_get(ctx.conn, ROUNDS_KEPT, at)
        .ok()
        .flatten()
        .and_then(|kept| kept.parse().ok())
        .unwrap_or_default()
}

/// The finding goes to you: it waits for your pick, and `why` is what the card says.
pub fn to_you(
    ctx: &mut Ctx,
    (pr, item): (&str, &str),
    why: &str,
    (by, job): (&str, &str),
) -> Result<(), Failure> {
    items::mov(ctx, pr, item, "your_call", by, job, None)?;
    keep::note_put(ctx.conn, SAID, &format!("{pr}/{item}"), why)
}

/// Your session answered the finding in state `from` (open, asked or debating) with no fix: the first answer opens the
/// debate, each later one is a round. The third round without agreement goes to you; its why is returned.
pub fn answered(
    ctx: &mut Ctx,
    (pr, item): (&str, &str),
    from: &str,
    (by, job): (&str, &str),
) -> Result<Option<String>, Failure> {
    let at = format!("{pr}/{item}");
    if from != "debating" {
        items::mov(ctx, pr, item, "debate", by, job, None)?;
        keep::note_put(ctx.conn, ROUNDS_KEPT, &at, "0")?;
        return Ok(None);
    }
    let round = rounds(ctx, &at) + 1;
    keep::note_put(ctx.conn, ROUNDS_KEPT, &at, &round.to_string())?;
    if round < ROUNDS {
        items::mov(ctx, pr, item, "round", by, job, None)?;
        return Ok(None);
    }
    let why = format!("{round} rounds without agreement");
    to_you(ctx, (pr, item), &why, (by, job))?;
    Ok(Some(why))
}
