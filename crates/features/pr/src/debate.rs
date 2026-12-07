use prw_core::table::Who;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::Failure;

use crate::engine::Ctx;
use crate::item::ItemEvent;
use crate::items::{ItemRow, PrItem, SAID};

pub const ROUNDS: u32 = 3;
const ROUNDS_KEPT: &str = "rounds";

const UNREAD: &str = "answer-unread";

pub struct Debate<'a> {
    pr: &'a str,
}

impl<'a> Debate<'a> {
    pub fn of(pr: &'a str) -> Debate<'a> {
        Debate { pr }
    }

    fn rounds(ctx: &Ctx, at: &str) -> u32 {
        keep::Keep::on(ctx.conn)
            .note_get(ROUNDS_KEPT, at)
            .ok()
            .flatten()
            .and_then(|kept| kept.parse().ok())
            .unwrap_or_default()
    }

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
        let round = Self::rounds(ctx, &at) + 1;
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

    pub fn read(&self, conn: &mut Connection, item: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(UNREAD, &format!("{}/{item}", self.pr))
    }

    pub fn pass_ended(&self, conn: &mut Connection, started: Option<&str>) -> Result<(), Failure> {
        for (at, given) in keep::Keep::on(conn).notes_under(UNREAD, &format!("{}/", self.pr))? {
            if started.is_none_or(|started| given.as_str() <= started) {
                keep::Keep::on(conn).note_del(UNREAD, &at)?;
            }
        }
        Ok(())
    }

    pub fn forget(&self, conn: &mut Connection) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del_under(UNREAD, &format!("{}/", self.pr))
    }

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
