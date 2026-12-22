use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Thread;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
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

    pub fn reach(&self, ctx: &mut Ctx, text: &str) -> Result<(), MessengerError> {
        self.reach_in(&DirectCtx::on(ctx), text)
    }

    fn reach_in(&self, lane: &impl CtxLane, text: &str) -> Result<(), MessengerError> {
        let sent = Messenger::of(self.state_dir, self.link).send(self.one, text);
        let (key, one, reached) = (self.key.to_string(), self.one.clone(), sent.is_ok());
        lane.write(move |ctx| {
            let keep = keep::Keep::on(ctx.conn);
            if reached {
                keep.note_del(UNREACHED, &key)
            } else {
                let failed = Self::failed(ctx, &key, &one).to_string();
                keep.note_put(UNREACHED, &key, &failed)
            }
        })
        .and_then(|noted| noted)
        .or_log("unreached note");
        sent
    }

    fn stale_after(ctx: &Ctx) -> i64 {
        let between_checks = Settings::of(ctx.state_dir).check_every(ctx.now);
        i64::try_from(between_checks)
            .unwrap_or(i64::MAX)
            .max(RETRY)
            .saturating_mul(2)
    }

    fn failed(ctx: &Ctx, key: &str, one: &Listed) -> Unreached {
        Unreached {
            session: one.session.clone(),
            first: Self::unreached(ctx.conn, key, one)
                .filter(|kept| uncounted::awake(kept.last, ctx.now) < Self::stale_after(ctx))
                .map_or(ctx.now, |kept| kept.first),
            last: ctx.now,
        }
    }

    fn notes(&self) -> Vec<String> {
        let key = self.key;
        self.ids.iter().map(|id| format!("{key}/{id}")).collect()
    }

    fn claim_in(&self, lane: &impl CtxLane) -> Result<bool, Failure> {
        if lane.read(|ctx| self.rests(ctx.conn, ctx.now))? {
            return Ok(false);
        }
        let notes = self.notes();
        lane.write(move |ctx| {
            let (keep, now) = (keep::Keep::on(ctx.conn), ctx.now.to_string());
            notes
                .iter()
                .try_for_each(|note| keep.note_put(TOLD, note, &now))
        })??;
        Ok(true)
    }

    fn give_back_in(&self, lane: &impl CtxLane) {
        let notes = self.notes();
        lane.write(move |ctx| {
            for note in notes {
                keep::Keep::on(ctx.conn)
                    .note_del(TOLD, &note)
                    .or_log("hold told note");
            }
        })
        .or_log("hold told note");
    }

    pub fn send(&self, ctx: &mut Ctx, text: &str) -> bool {
        self.send_in(&DirectCtx::on(ctx), text)
    }

    pub fn send_in(&self, lane: &impl CtxLane, text: &str) -> bool {
        let key = self.key;
        match self.claim_in(lane) {
            Ok(true) => {}
            Ok(false) => return false,
            Err(why) => {
                log::action(&format!("{key}: {}", why.line));
                return false;
            }
        }
        if let Err(why) = self.reach_in(lane, text) {
            log::action(&format!("{key}: {} was not told: {why}", self.one.name));
            self.give_back_in(lane);
            return false;
        }
        true
    }
}
