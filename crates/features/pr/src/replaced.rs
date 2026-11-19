//! The head a push of PR Watch replaced, kept by PR key until a picture shows another head. A check that read GitHub
//! before the push still brings the old head, and what was true of it (behind, in conflict): such a picture is not
//! news. The PR waits for a picture with the pushed head.
use prw_core::wire::Failure;
use prw_core::{keep, log};

use crate::engine::Ctx;
use crate::picture::Picture;

const KEPT: &str = "head-replaced";

/// How long the old head is read as old, in seconds. After it, someone put the branch back there: it is news.
const WAIT: i64 = 5 * 60;

/// The replaced head of one PR, by its key.
pub struct Replaced<'a> {
    key: &'a str,
}

impl<'a> Replaced<'a> {
    pub fn of(key: &'a str) -> Self {
        Self { key }
    }

    /// PR Watch pushed over `old`, the PR's head until now.
    pub fn keep(&self, ctx: &mut Ctx, old: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(KEPT, self.key, &format!("{old} {}", ctx.now))
    }

    /// True when the open PR's `picture` still has the head PR Watch's last push replaced: it was read before the
    /// push. Any other head ends the wait (GitHub shows the push, or a later one), and so does `WAIT`.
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
        if picture.head == old && fresh {
            log::action(&format!(
                "{key}: its picture was read before PR Watch's push: it waits for the next"
            ));
            return Ok(true);
        }
        keep::Keep::on(ctx.conn).note_del(KEPT, key)?;
        Ok(false)
    }
}
