use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_pr::picture::Thread;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::uncounted;

use crate::listed::Listed;
use crate::messenger::Messenger;
use crate::unreached::Unreached;
use crate::MessengerError;

pub const TOLD: &str = "holdtold";
pub const UNREACHED: &str = "holdunreached";
pub const RETRY: i64 = 10 * 60;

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

    pub fn unreached(conn: &Db, key: &str, one: &Listed) -> Option<Unreached> {
        let kept = Unreached::read(&keep::Keep::on(conn).note_get(UNREACHED, key).ok()??)?;
        let since = keep::Keep::on(conn)
            .note_get(autofix::HELD_SINCE, key)
            .ok()
            .flatten()
            .and_then(|at| at.parse::<i64>().ok());
        let heard = Self::heard(conn, key);
        (kept.session == one.session
            && since.is_none_or(|since| kept.first >= since)
            && heard.is_none_or(|heard| heard < kept.last))
        .then_some(kept)
    }

    fn heard(conn: &Db, key: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .notes_under(Thread::READ, &format!("{key}/"))
            .ok()?
            .into_iter()
            .filter_map(|(_, at)| at.parse::<i64>().ok())
            .max()
    }

    pub fn rests(&self, conn: &Db, now: i64) -> bool {
        Self::unreached(conn, self.key, self.one)
            .is_some_and(|kept| uncounted::awake(kept.last, now) < RETRY)
    }

    pub fn reach(&self, ctx: &Ctx, text: &str) -> Result<(), MessengerError> {
        let sent = Messenger::of(self.state_dir, self.link).send(self.one, text);
        let keep = keep::Keep::on(ctx.conn);
        let noted = if sent.is_ok() {
            keep.note_del(UNREACHED, self.key)
        } else {
            keep.note_put(UNREACHED, self.key, &self.failed(ctx).to_string())
        };
        noted.or_log("unreached note");
        sent
    }

    fn stale_after(&self, now: i64) -> i64 {
        let between_checks = Settings::of(self.state_dir).check_every(now);
        i64::try_from(between_checks)
            .unwrap_or(i64::MAX)
            .max(RETRY)
            .saturating_mul(2)
    }

    fn failed(&self, ctx: &Ctx) -> Unreached {
        Unreached {
            session: self.one.session.clone(),
            first: Self::unreached(ctx.conn, self.key, self.one)
                .filter(|kept| uncounted::awake(kept.last, ctx.now) < self.stale_after(ctx.now))
                .map_or(ctx.now, |kept| kept.first),
            last: ctx.now,
        }
    }

    pub fn send(&self, ctx: &mut Ctx, text: &str) -> bool {
        if self.rests(ctx.conn, ctx.now) {
            return false;
        }
        let key = self.key;
        let now = ctx.now.to_string();
        for id in self.ids {
            if let Err(why) = keep::Keep::on(ctx.conn).note_put(TOLD, &format!("{key}/{id}"), &now)
            {
                log::action(&format!("{key}: {}", why.line));
                return false;
            }
        }
        if let Err(why) = self.reach(ctx, text) {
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
