//! The debate of a finding between your session and the review. Each later answer of your session is a round; the
//! review gives its verdict (`prw review settle`, in prw-reviews). The third round without agreement, or a position
//! said again, goes to you (state "your call", its why on the card): nobody answers it until you pick.
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{clock, keep};

use crate::engine::Ctx;
use crate::item::ItemEvent;
use crate::items::{ItemRow, PrItem, SAID};

/// Rounds without agreement before the finding goes to you.
pub const ROUNDS: u32 = 3;
/// The note of the rounds a debate had (key: `<pr>/<item>`).
const ROUNDS_KEPT: &str = "rounds";

/// The note that your session's answer waits for the review to read (key: `<pr>/<item>`, value: when it was given).
/// Put by `answered`; the review's verdict on the finding takes it away, and so does the end of a pass that started
/// after the answer. The picture carries it, and a pass of the private review starts for it.
const UNREAD: &str = "answer-unread";

/// The debates of one PR's findings.
pub struct Debate<'a> {
    pr: &'a str,
}

impl<'a> Debate<'a> {
    pub fn of(pr: &'a str) -> Debate<'a> {
        Debate { pr }
    }

    fn rounds(&self, ctx: &Ctx, at: &str) -> u32 {
        keep::Keep::on(ctx.conn)
            .note_get(ROUNDS_KEPT, at)
            .ok()
            .flatten()
            .and_then(|kept| kept.parse().ok())
            .unwrap_or_default()
    }

    /// The finding goes to you: it waits for your pick, and `why` is what the card says.
    pub fn to_you(
        &self,
        ctx: &mut Ctx,
        item: &str,
        why: &str,
        who: Who,
        job: &str,
    ) -> Result<(), Failure> {
        let pr = self.pr;
        PrItem::of(pr, item).advance(ctx, ItemEvent::YourCall, who, job)?;
        keep::Keep::on(ctx.conn).note_put(SAID, &format!("{pr}/{item}"), why)
    }

    /// Your session answered the finding in state `from` (open, asked or debating) with no fix: the first answer opens
    /// the debate, each later one is a round. The third round without agreement goes to you; its why is returned.
    pub fn answered(
        &self,
        ctx: &mut Ctx,
        item: &str,
        from: &str,
        who: Who,
        job: &str,
    ) -> Result<Option<String>, Failure> {
        let pr = self.pr;
        let at = format!("{pr}/{item}");
        if from != "debating" {
            PrItem::of(pr, item).advance(ctx, ItemEvent::Debate, who, job)?;
            keep::Keep::on(ctx.conn).note_put(ROUNDS_KEPT, &at, "0")?;
            keep::Keep::on(ctx.conn).note_put(UNREAD, &at, &clock::stamp(ctx.now))?;
            return Ok(None);
        }
        let round = self.rounds(ctx, &at) + 1;
        keep::Keep::on(ctx.conn).note_put(ROUNDS_KEPT, &at, &round.to_string())?;
        if round < ROUNDS {
            PrItem::of(pr, item).advance(ctx, ItemEvent::Round, who, job)?;
            keep::Keep::on(ctx.conn).note_put(UNREAD, &at, &clock::stamp(ctx.now))?;
            return Ok(None);
        }
        let why = format!("{round} rounds without agreement");
        self.to_you(ctx, item, &why, who, job)?;
        Ok(Some(why))
    }

    /// The review gave its verdict on the finding: its answer is read.
    pub fn read(&self, conn: &mut Connection, item: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(UNREAD, &format!("{}/{item}", self.pr))
    }

    /// A pass of the PR ended: it read every answer given before it started (`started`, a stamp; none: all of them).
    pub fn pass_ended(&self, conn: &mut Connection, started: Option<&str>) -> Result<(), Failure> {
        for (at, given) in keep::Keep::on(conn).notes_under(UNREAD, &format!("{}/", self.pr))? {
            if started.is_none_or(|started| given.as_str() <= started) {
                keep::Keep::on(conn).note_del(UNREAD, &at)?;
            }
        }
        Ok(())
    }

    /// No review will read the answers of this PR: they wait no more.
    pub fn forget(&self, conn: &mut Connection) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del_under(UNREAD, &format!("{}/", self.pr))
    }

    /// The findings of the PR in Debating: (item, whether the review has not read the answer yet).
    pub fn debating(&self, ctx: &Ctx) -> Result<Vec<(String, bool)>, Failure> {
        let pr = self.pr;
        let mut found = Vec::new();
        for row in ItemRow::list(ctx, pr)? {
            if row.kind == "finding" && row.state == "debating" {
                let unread = keep::Keep::on(ctx.conn)
                    .note_get(UNREAD, &format!("{pr}/{}", row.item))?
                    .is_some();
                found.push((row.item, unread));
            }
        }
        Ok(found)
    }
}
