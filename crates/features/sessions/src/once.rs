//! A message to a session of yours, sent once per id: each id is claimed before the send, so a check that overlaps does
//! not send it twice, and the claim is undone when the send fails.
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{keep, log};
use prw_pr::engine::Ctx;

use crate::listed::Listed;
use crate::messenger::Messenger;

/// When an id was told to the holder of a PR (key: `<pr>/<id>`).
pub const TOLD: &str = "holdtold";

/// The ids `ids` of the PR `key`, for the session `one`.
pub struct Once<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub ids: &'a [String],
    pub one: &'a Listed,
}

impl Once<'_> {
    /// When the id was told to the holder of the PR.
    pub fn at(conn: &Connection, key: &str, id: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(TOLD, &format!("{key}/{id}"))
            .ok()??
            .parse()
            .ok()
    }

    /// Send `text`. False when it was not sent.
    pub fn send(&self, ctx: &mut Ctx, text: &str) -> bool {
        let key = self.key;
        let now = ctx.now.to_string();
        for id in self.ids {
            if let Err(why) = keep::Keep::on(ctx.conn).note_put(TOLD, &format!("{key}/{id}"), &now)
            {
                log::action(&format!("{key}: {}", why.line));
                return false;
            }
        }
        if let Err(why) = Messenger::of(self.state_dir).send(self.one, text) {
            log::action(&format!("{key}: {} was not told: {why}", self.one.name));
            for id in self.ids {
                let _ = keep::Keep::on(ctx.conn).note_del(TOLD, &format!("{key}/{id}"));
            }
            return false;
        }
        true
    }
}
