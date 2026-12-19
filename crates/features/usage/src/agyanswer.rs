use std::sync::atomic::{AtomicBool, Ordering};

use prw_core::cli::providers::Providers;
use prw_core::cli::usagegroup::UsageGroup;
use prw_core::cli::Cli;
use prw_store::store::{self, Db};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::lane::{DirectDb, UsageLane};
use crate::store::Note;

const SAVED: Note = Note {
    kind: "usage-agy",
    key: "answer",
};
const KEPT: i64 = 300;

static ASKING: AtomicBool = AtomicBool::new(false);

pub trait AgyUsage {
    fn groups(&self, state_dir: &StateDir) -> Vec<UsageGroup>;

    fn renew(&self, state_dir: &StateDir, now: i64) {
        AgyAnswer::ask(self, state_dir, now);
    }
}

pub struct RealAgyUsage;

impl AgyUsage for RealAgyUsage {
    fn groups(&self, state_dir: &StateDir) -> Vec<UsageGroup> {
        if Providers::new(state_dir).standing_for(Cli::Agy).is_in() {
            Cli::Agy
                .provider()
                .usage_groups(state_dir)
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    fn renew(&self, state_dir: &StateDir, now: i64) {
        if ASKING.swap(true, Ordering::SeqCst) {
            return;
        }
        let state_dir = state_dir.clone();
        std::thread::spawn(move || {
            AgyAnswer::ask(&RealAgyUsage, &state_dir, now);
            ASKING.store(false, Ordering::SeqCst);
        });
    }
}

#[derive(Clone)]
pub struct AgyAnswer {
    pub groups: Vec<UsageGroup>,
    pub at: i64,
}

impl AgyAnswer {
    pub fn last(
        conn: &mut Db,
        state_dir: &StateDir,
        agy: &dyn AgyUsage,
        now: i64,
    ) -> Result<AgyAnswer, Failure> {
        Self::last_in(&DirectDb::on(conn), state_dir, agy, now)
    }

    pub fn last_in(
        lane: &impl UsageLane,
        state_dir: &StateDir,
        agy: &dyn AgyUsage,
        now: i64,
    ) -> Result<AgyAnswer, Failure> {
        let Some(saved) = lane.read(Self::saved)?? else {
            let first = AgyAnswer {
                groups: agy.groups(state_dir),
                at: now,
            };
            let to_save = first.clone();
            lane.write(move |conn| to_save.save(conn))??;
            return Ok(first);
        };
        if now - saved.at < KEPT {
            return Ok(saved);
        }
        agy.renew(state_dir, now);
        Ok(lane.read(Self::saved)??.unwrap_or(saved))
    }

    fn ask<A: AgyUsage + ?Sized>(agy: &A, state_dir: &StateDir, now: i64) {
        let answer = AgyAnswer {
            groups: agy.groups(state_dir),
            at: now,
        };
        let kept = store::open(&state_dir.db())
            .map_err(|why| why.to_string())
            .and_then(|mut conn| answer.save(&mut conn).map_err(|why| why.line));
        if let Err(why) = kept {
            prw_core::log::action(&format!("Antigravity usage: {why}"));
        }
    }

    fn saved(conn: &Db) -> Result<Option<AgyAnswer>, Failure> {
        let mut found = SAVED.get(conn)?;
        let at = found["at"].as_i64();
        let groups = serde_json::from_value(found["groups"].take()).ok();
        Ok(at.zip(groups).map(|(at, groups)| AgyAnswer { groups, at }))
    }

    fn save(&self, conn: &mut Db) -> Result<(), Failure> {
        SAVED.put(conn, &json!({"at": self.at, "groups": self.groups}))
    }
}

#[cfg(test)]
#[path = "tests/agyanswer.rs"]
mod tests;
