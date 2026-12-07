use prw_core::log;
use prw_store::keep;
use prw_types::failure::Failure;

use crate::engine::Ctx;
use crate::picture::Picture;

const KEPT: &str = "head-replaced";

const WAIT: i64 = 5 * 60;

pub struct Replaced<'a> {
    key: &'a str,
}

impl<'a> Replaced<'a> {
    pub fn of(key: &'a str) -> Self {
        Self { key }
    }

    pub fn keep(&self, ctx: &mut Ctx, old: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(KEPT, self.key, &format!("{old} {}", ctx.now))
    }

    pub fn read_before_push(&self, ctx: &mut Ctx, picture: &Picture) -> Result<bool, Failure> {
        let key = self.key;
        let Some(kept) = keep::Keep::on(ctx.conn).note_get(KEPT, key)? else {
            return Ok(false);
        };
        if picture.merged || picture.closed {
            return Ok(false);
        }
        let (old, at) = kept.split_once(' ').unwrap_or((&kept, ""));
        let fresh = at
            .parse::<i64>()
            .is_ok_and(|pushed| ctx.now - pushed < WAIT);
        if picture.head_str() == old && fresh {
            log::action(&format!(
                "{key}: its picture was read before PR Watch's push: it waits for the next"
            ));
            return Ok(true);
        }
        keep::Keep::on(ctx.conn).note_del(KEPT, key)?;
        Ok(false)
    }
}
