use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::rebase::{By, Rebase};
use crate::rebases::Rebases;

const FROM: &str = prw_push::push::REBASED_FROM;

pub(crate) struct Followers<'a> {
    pub(crate) rebases: Rebases<'a>,
}

impl Followers<'_> {
    pub(crate) fn of(ctx: &Ctx, below: &Picture) -> Vec<Picture> {
        PullRequest::open_keys(ctx)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|key| ctx.picture(&key).ok())
            .filter(|other| other.mine && below.is_below(other))
            .collect()
    }

    pub(crate) fn move_in(&self, lane: &impl CtxLane, key: &str, by: By) {
        if let Err(why) = self.try_move_in(lane, key, by) {
            log::action(&format!("{key}: the PRs built on it stay: {}", why.line));
        }
    }

    fn try_move_in(&self, lane: &impl CtxLane, key: &str, by: By) -> Result<(), Failure> {
        let (below, old, above) = lane.read(|ctx| {
            let below = ctx.picture(key)?;
            let old = keep::Keep::on(ctx.conn).note_get(FROM, key)?;
            let above = Self::of(ctx, &below);
            Ok::<_, Failure>((below, old, above))
        })??;
        let Some(old) = old else {
            return Ok(());
        };
        let new = below.head_str();
        let number = key.parse::<PrKey>()?.number();
        let why = format!(
            "#{number} rebased: its own commits move onto {}",
            Rebase::short(new)
        );
        for other in above.iter().filter(|other| other.head_str() != new) {
            if let Err(failed) = self.one_in(lane, other, &old, &why, by) {
                log::action(&format!("{}: {}", other.key, failed.line));
            }
        }
        Ok(())
    }

    fn one_in(
        &self,
        lane: &impl CtxLane,
        other: &Picture,
        old: &str,
        why: &str,
        by: By,
    ) -> Result<(), Failure> {
        if !self.holds(other, old)? {
            return Ok(());
        }
        let (key, why) = (other.key.clone(), why.to_string());
        lane.write(move |ctx| PullRequest::load(ctx, &key)?.fall_behind(ctx, Who::App, &why))??;
        self.rebases
            .run_under_in(lane, &other.key, None, by, false)
            .map(drop)
    }

    fn holds(&self, other: &Picture, old: &str) -> Result<bool, Failure> {
        let (repo, _) =
            Rebase::repo_of(self.rebases.state_dir, &other.key, Some(self.rebases.host))?;
        let clone = self
            .rebases
            .checkouts()
            .clone_fetch(&repo, &[&other.branch])
            .map_err(prw_types::failure::usage)?;
        Ok(self.rebases.git.is_ancestor(&clone, old, other.head_str()))
    }
}
