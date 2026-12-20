use std::sync::atomic::{AtomicBool, Ordering};

use prw_core::cli::providererror::ProviderError;
use prw_core::cli::providers::Providers;
use prw_core::cli::usagegroup::UsageGroup;
use prw_core::cli::Cli;
use prw_store::store::{self, Db};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::lane::{DirectDb, UsageLane};
use crate::reading::ESTIMATED_FOR;
use crate::store::Note;

const SAVED: Note = Note {
    kind: "usage-agy",
    key: "answer",
};
const KEPT: i64 = 300;

static ASKING: AtomicBool = AtomicBool::new(false);

struct Asking;

impl Asking {
    fn take() -> Option<Asking> {
        (!ASKING.swap(true, Ordering::SeqCst)).then_some(Asking)
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        ASKING.store(false, Ordering::SeqCst);
    }
}

pub trait AgyUsage {
    fn groups(&self, state_dir: &StateDir) -> Result<Vec<UsageGroup>, ProviderError>;

    fn renew(&self, state_dir: &StateDir, now: i64) {
        AgyAnswer::ask(self, state_dir, now);
    }
}

pub struct RealAgyUsage;

impl AgyUsage for RealAgyUsage {
    fn groups(&self, state_dir: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        if !Providers::new(state_dir).standing_for(Cli::Agy).is_in() {
            return Err(ProviderError::Failed(
                "Antigravity is not signed in".to_string(),
            ));
        }
        Cli::Agy.provider().usage_groups(state_dir)
    }

    fn renew(&self, state_dir: &StateDir, now: i64) {
        let Some(asking) = Asking::take() else {
            return;
        };
        let state_dir = state_dir.clone();
        std::thread::spawn(move || {
            let _asking = asking;
            AgyAnswer::ask(&RealAgyUsage, &state_dir, now);
        });
    }
}

#[derive(Clone)]
pub struct AgyAnswer {
    pub groups: Vec<UsageGroup>,
    pub at: i64,
    pub asked: i64,
    pub cant_read: bool,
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
            let first = Self::answered(None, agy.groups(state_dir), now);
            let to_save = first.clone();
            lane.write(move |conn| to_save.save(conn))??;
            return Ok(first.shown(now));
        };
        if now - saved.asked < KEPT {
            return Ok(saved.shown(now));
        }
        agy.renew(state_dir, now);
        Ok(lane.read(Self::saved)??.unwrap_or(saved).shown(now))
    }

    fn answered(
        before: Option<AgyAnswer>,
        reply: Result<Vec<UsageGroup>, ProviderError>,
        now: i64,
    ) -> AgyAnswer {
        match (reply, before) {
            (Ok(groups), _) => AgyAnswer {
                groups,
                at: now,
                asked: now,
                cant_read: false,
            },
            (Err(_), Some(before)) => AgyAnswer {
                asked: now,
                ..before
            },
            (Err(_), None) => AgyAnswer {
                groups: Vec::new(),
                at: 0,
                asked: now,
                cant_read: true,
            },
        }
    }

    fn shown(self, now: i64) -> AgyAnswer {
        if self.at == 0 || now - self.at > ESTIMATED_FOR {
            return AgyAnswer {
                groups: Vec::new(),
                cant_read: true,
                ..self
            };
        }
        AgyAnswer {
            cant_read: false,
            ..self
        }
    }

    fn ask<A: AgyUsage + ?Sized>(agy: &A, state_dir: &StateDir, now: i64) {
        let reply = agy.groups(state_dir);
        if let Err(why) = &reply {
            prw_core::log::action(&format!("Antigravity usage: {why}"));
        }
        let kept = store::open(&state_dir.db())
            .map_err(|why| why.to_string())
            .and_then(|mut conn| {
                let before = Self::saved(&conn).map_err(|why| why.line)?;
                Self::answered(before, reply, now)
                    .save(&mut conn)
                    .map_err(|why| why.line)
            });
        if let Err(why) = kept {
            prw_core::log::action(&format!("Antigravity usage: {why}"));
        }
    }

    fn saved(conn: &Db) -> Result<Option<AgyAnswer>, Failure> {
        let mut found = SAVED.get(conn)?;
        let at = found["at"].as_i64();
        let asked = found["asked"].as_i64().or(at);
        let groups = serde_json::from_value(found["groups"].take()).ok();
        Ok(at
            .zip(asked)
            .zip(groups)
            .map(|((at, asked), groups)| AgyAnswer {
                groups,
                at,
                asked,
                cant_read: false,
            }))
    }

    fn save(&self, conn: &mut Db) -> Result<(), Failure> {
        SAVED.put(
            conn,
            &json!({"at": self.at, "asked": self.asked, "groups": self.groups}),
        )
    }
}

#[cfg(test)]
#[path = "tests/agyanswer.rs"]
mod tests;
