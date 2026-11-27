use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{keep, log};

use crate::claims::Claims;
use crate::plan::Plan;
use crate::prs::Pr;

const KIND: &str = "left-by-hand";
const BY: &str = "PR Watch";

pub(crate) struct LeftByHand<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub prs: &'a [Pr],
}

impl LeftByHand<'_> {
    pub(crate) fn keep(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        status: &str,
        now: i64,
    ) -> Option<String> {
        let Self {
            state_dir,
            key,
            prs,
        } = *self;
        let what = Plan::of(state_dir, key).hand?;
        let merged: Vec<&str> = prs
            .iter()
            .filter(|pr| pr.merged)
            .map(|pr| pr.number.as_str())
            .collect();
        let said = format!("{}: {what}", merged.join(" "));
        let kept = keep::Keep::on(conn).note_get(KIND, key).ok().flatten();
        if kept.as_deref() == Some(said.as_str()) {
            return None;
        }
        let _ = Claims::own(state_dir, reg, conn, key, BY, &what, now);
        let _ = keep::Keep::on(conn).note_put(KIND, key, &said);
        let line = format!("{key}: left in {status}, a part by hand is left: {what}");
        log::action(&line);
        Some(line)
    }
}
