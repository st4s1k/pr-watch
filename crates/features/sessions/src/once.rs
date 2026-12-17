use prw_core::cli::provider::Provider;
use prw_core::log::{self, OrLog};
use prw_pr::engine::Ctx;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;

use crate::listed::Listed;
use crate::messenger::Messenger;

pub const TOLD: &str = "holdtold";

pub struct Once<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub ids: &'a [String],
    pub one: &'a Listed,
    pub link: &'a dyn Provider,
}

impl Once<'_> {
    pub fn at(conn: &Db, key: &str, id: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(TOLD, &format!("{key}/{id}"))
            .ok()??
            .parse()
            .ok()
    }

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
        if let Err(why) = Messenger::of(self.state_dir, self.link).send(self.one, text) {
            log::action(&format!("{key}: {} was not told: {why}", self.one.name));
            for id in self.ids {
                keep::Keep::on(ctx.conn)
                    .note_del(TOLD, &format!("{key}/{id}"))
                    .or_log("hold told note");
            }
            return false;
        }
        true
    }
}
