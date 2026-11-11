//! The debate of a finding between your session and the review. Each later answer of your session is a round; the
//! review gives its verdict (`prw review settle`, in prw-reviews). The third round without agreement, or a position
//! said again, goes to you (state "your call", its why on the card): nobody answers it until you pick.
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{clock, keep};

use crate::engine::Ctx;
use crate::item::ItemEvent;
use crate::items::{self, PrItem, SAID};

/// Rounds without agreement before the finding goes to you.
pub const ROUNDS: u32 = 3;
/// The note of the rounds a debate had (key: `<pr>/<item>`).
const ROUNDS_KEPT: &str = "rounds";

/// The note that your session's answer waits for the review to read (key: `<pr>/<item>`, value: when it was given).
/// Put by `answered`; the review's verdict on the finding takes it away, and so does the end of a pass that started
/// after the answer. The picture carries it, and a pass of the private review starts for it.
const UNREAD: &str = "answer-unread";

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
    (who, job): (Who, &str),
) -> Result<(), Failure> {
    PrItem::of(pr, item).advance(ctx, ItemEvent::YourCall, who, job)?;
    keep::note_put(ctx.conn, SAID, &format!("{pr}/{item}"), why)
}

/// Your session answered the finding in state `from` (open, asked or debating) with no fix: the first answer opens the
/// debate, each later one is a round. The third round without agreement goes to you; its why is returned.
pub fn answered(
    ctx: &mut Ctx,
    (pr, item): (&str, &str),
    from: &str,
    (who, job): (Who, &str),
) -> Result<Option<String>, Failure> {
    let at = format!("{pr}/{item}");
    if from != "debating" {
        PrItem::of(pr, item).advance(ctx, ItemEvent::Debate, who, job)?;
        keep::note_put(ctx.conn, ROUNDS_KEPT, &at, "0")?;
        keep::note_put(ctx.conn, UNREAD, &at, &clock::stamp(ctx.now))?;
        return Ok(None);
    }
    let round = rounds(ctx, &at) + 1;
    keep::note_put(ctx.conn, ROUNDS_KEPT, &at, &round.to_string())?;
    if round < ROUNDS {
        PrItem::of(pr, item).advance(ctx, ItemEvent::Round, who, job)?;
        keep::note_put(ctx.conn, UNREAD, &at, &clock::stamp(ctx.now))?;
        return Ok(None);
    }
    let why = format!("{round} rounds without agreement");
    to_you(ctx, (pr, item), &why, (who, job))?;
    Ok(Some(why))
}

/// The review gave its verdict on the finding: its answer is read.
pub fn read(conn: &mut Connection, (pr, item): (&str, &str)) -> Result<(), Failure> {
    keep::note_del(conn, UNREAD, &format!("{pr}/{item}"))
}

/// A pass of the PR ended: it read every answer given before it started (`started`, a stamp; none: all of them).
pub fn pass_ended(conn: &mut Connection, pr: &str, started: Option<&str>) -> Result<(), Failure> {
    for (at, given) in keep::notes_under(conn, UNREAD, &format!("{pr}/"))? {
        if started.is_none_or(|started| given.as_str() <= started) {
            keep::note_del(conn, UNREAD, &at)?;
        }
    }
    Ok(())
}

/// No review will read the answers of this PR: they wait no more.
pub fn forget(conn: &mut Connection, pr: &str) -> Result<(), Failure> {
    keep::note_del_under(conn, UNREAD, &format!("{pr}/"))
}

/// The findings of the PR in Debating: (item, whether the review has not read the answer yet).
pub fn debating(ctx: &Ctx, pr: &str) -> Result<Vec<(String, bool)>, Failure> {
    let mut found = Vec::new();
    for row in items::list(ctx, pr)? {
        if row.kind == "finding" && row.state == "debating" {
            let unread = keep::note_get(ctx.conn, UNREAD, &format!("{pr}/{}", row.item))?.is_some();
            found.push((row.item, unread));
        }
    }
    Ok(found)
}
