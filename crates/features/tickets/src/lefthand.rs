use std::sync::Arc;

use prw_core::log::{self, OrLog};
use prw_sessions::lane::{Direct, Lane};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;

use crate::claims::Claims;
use crate::localwork::LocalWork;
use crate::prs::Pr;
use crate::steps::Steps;
use crate::Error;

const KIND: &str = prw_store::door::LEFT_BY_HAND;
const BY: &str = "PR Watch";

pub(crate) struct LeftByHand<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub prs: &'a [Pr],
}

impl LeftByHand<'_> {
    pub(crate) fn task(conn: &Db, key: &str, step: Option<&str>) -> Option<String> {
        if !matches!(step, Some("not_yours" | "moving_jira" | "done")) {
            return None;
        }
        let said = keep::Keep::on(conn).note_get(KIND, key).ok().flatten()?;
        let (_, what) = said.split_once(": ")?;
        Some(format!("Yours: {what}. Then close {key} in Jira."))
    }

    pub(crate) fn left(state_dir: &StateDir, conn: &Db, key: &str) -> Option<String> {
        let hand = Steps::of(state_dir, conn, key).hand()?;
        match LocalWork::of(state_dir, key) {
            Some(local) => local.yours(),
            None => Some(hand),
        }
    }

    pub(crate) fn clear(claims: &Claims<'_>, reg: &Registry, conn: &mut Db, key: &str, now: i64) {
        Self::clear_in(claims, &Direct::on(conn), &Arc::new(reg.clone()), key, now);
    }

    pub(crate) fn clear_in(
        claims: &Claims<'_>,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
    ) {
        let own = key.to_string();
        let kept = lane.write(move |conn| {
            let kept = keep::Keep::on(conn).note_get(KIND, &own)?;
            if kept.is_some() {
                keep::Keep::on(conn)
                    .note_del(KIND, &own)
                    .or_log("left-hand note");
            }
            Ok::<_, Error>(kept.is_some())
        });
        match kept.map_err(Error::from).flatten() {
            Ok(true) => claims
                .release_in(lane, reg, key, now)
                .or_log("left-hand claim"),
            Ok(false) => {}
            Err(why) => Err::<(), _>(why).or_log("left-hand note"),
        }
    }

    pub(crate) fn keep(
        &self,
        claims: &Claims<'_>,
        reg: &Registry,
        conn: &mut Db,
        status: &str,
        now: i64,
    ) -> Option<String> {
        let Self {
            state_dir,
            key,
            prs,
        } = *self;
        let what = Self::left(state_dir, conn, key)?;
        let merged: Vec<String> = prs
            .iter()
            .filter(|pr| pr.merged)
            .map(|pr| pr.number.to_string())
            .collect();
        let said = format!("{}: {what}", merged.join(" "));
        let kept = keep::Keep::on(conn).note_get(KIND, key).ok().flatten();
        if kept.as_deref() == Some(said.as_str()) {
            return None;
        }
        claims
            .own(reg, conn, key, BY, &what, now)
            .or_log("left-hand claim");
        keep::Keep::on(conn)
            .note_put(KIND, key, &said)
            .or_log("left-hand note");
        let line = format!("{key}: left in {status}, a part by hand is left: {what}");
        log::action(&line);
        Some(line)
    }
}

#[cfg(test)]
#[path = "tests/lefthand.rs"]
mod tests;
