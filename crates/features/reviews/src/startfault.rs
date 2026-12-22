use prw_pr::engine::Ctx;
use prw_store::door;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::pass::PASS;

const KIND: &str = "pass start fault";
const WAIT: i64 = 600;

pub(crate) struct StartFault {
    since: i64,
    told: Option<i64>,
}

impl StartFault {
    pub(crate) fn read(ctx: &Ctx, key: &str) -> Result<Option<Self>, Failure> {
        let Some(kept) = door::Kept::read(ctx.conn, PASS, key)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            since: kept.since,
            told: keep::Keep::on(ctx.conn)
                .note_get(KIND, key)?
                .and_then(|text| text.parse().ok()),
        }))
    }

    pub(crate) fn stands(&self) -> bool {
        self.told == Some(self.since)
    }

    pub(crate) fn is_due(&self, now: i64) -> bool {
        now - self.since >= WAIT && !self.stands()
    }

    pub(crate) fn tell(&self, conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(KIND, key, &self.since.to_string())
    }

    pub(crate) fn forget(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(KIND, key)
    }
}

#[cfg(test)]
#[path = "tests/startfault.rs"]
mod tests;
