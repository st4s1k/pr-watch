use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_push::rebasedfrom::RebasedFrom;
use prw_sessions::owner::Looked;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::act::{Act, REBASE_SWITCH};
use crate::conflict::ConflictJob;
use crate::rebase::{By, Rebase};
use crate::rebases::Rebases;
use crate::told::{Held, Holder, News, Telling};

#[derive(Clone, Copy)]
struct BaseHeads<'h> {
    old: &'h [String],
    new: &'h str,
}

enum Hold<'a> {
    Yours(Box<Held<'a>>),
    AtWork,
    Free,
}

pub(crate) struct Followers<'a> {
    rebases: Rebases<'a>,
    looked: Looked,
}

impl<'a> Followers<'a> {
    pub(crate) fn new(rebases: Rebases<'a>) -> Self {
        Self {
            rebases,
            looked: Looked::default(),
        }
    }

    pub(crate) fn free(
        &self,
        lane: &impl CtxLane,
        below: &Picture,
    ) -> Result<Vec<Picture>, Failure> {
        let mut above = lane.read(|ctx| Self::of(ctx, below))?;
        above.retain(|other| match self.hold_on(lane, other) {
            Ok(hold) => matches!(hold, Hold::Free),
            Err(why) => {
                log::action(&format!("{}: {}", other.key, why.line));
                false
            }
        });
        Ok(above)
    }

    fn hold_on(&self, lane: &impl CtxLane, other: &Picture) -> Result<Hold<'_>, Failure> {
        let holder = Holder {
            rebases: self.rebases,
            looked: &self.looked,
        };
        if let Some(held) = lane.read(|ctx| holder.of(ctx, &other.key))?? {
            return Ok(Hold::Yours(Box::new(held)));
        }
        let conflict = ConflictJob::of(self.rebases);
        let at_work =
            lane.read(|ctx| ctx.reg.is_running(&other.key))? || conflict.goes_on(lane, other)?;
        Ok(if at_work { Hold::AtWork } else { Hold::Free })
    }

    fn of(ctx: &Ctx, below: &Picture) -> Vec<Picture> {
        PullRequest::open_keys(ctx)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|key| ctx.picture(&key).ok())
            .filter(|other| other.mine && below.is_below(other))
            .collect()
    }

    pub(crate) fn pushed(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        RebasedFrom::keys(ctx.conn)
    }

    pub(crate) fn any(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(!Self::of(ctx, &ctx.picture(key)?).is_empty())
    }

    pub(crate) fn move_in(&self, lane: &impl CtxLane, key: &str, by: By) {
        if let Err(why) = self.try_move_in(lane, key, by) {
            log::action(&format!("{key}: the PRs built on it stay: {}", why.line));
        }
    }

    fn try_move_in(&self, lane: &impl CtxLane, key: &str, by: By) -> Result<(), Failure> {
        let (below, old_heads, above) = lane.read(|ctx| {
            let below = ctx.picture(key)?;
            let old_heads = RebasedFrom::heads(ctx.conn, key)?;
            let above = Self::of(ctx, &below);
            Ok::<_, Failure>((below, old_heads, above))
        })??;
        if old_heads.is_empty() {
            return Ok(());
        }
        let heads = BaseHeads {
            old: &old_heads,
            new: below.head_str(),
        };
        let number = key.parse::<PrKey>()?.number();
        let why = format!(
            "#{number} rebased: its own commits move onto {}",
            Rebase::short(heads.new)
        );
        for other in above.iter().filter(|other| other.head_str() != heads.new) {
            if let Err(failed) = self.one_in(lane, other, heads, &why, by) {
                log::action(&format!("{}: {}", other.key, failed.line));
            }
        }
        Ok(())
    }

    fn one_in(
        &self,
        lane: &impl CtxLane,
        other: &Picture,
        heads: BaseHeads<'_>,
        why: &str,
        by: By,
    ) -> Result<(), Failure> {
        if !self.behind(other, heads)? {
            return Ok(());
        }
        match self.hold_on(lane, other)? {
            Hold::Yours(held) => return Self::leave_alone(lane, &held, heads.new),
            Hold::AtWork => return Ok(()),
            Hold::Free => {}
        }
        if !lane.read(|ctx| Self::may_move(ctx, &other.key, by))?? {
            return Ok(());
        }
        let (key, why) = (other.key.clone(), why.to_string());
        lane.write(move |ctx| PullRequest::load(ctx, &key)?.fall_behind(ctx, Who::App, &why))??;
        self.rebases
            .run_under_in(lane, &other.key, None, by, false)
            .map(drop)
    }

    fn leave_alone(lane: &impl CtxLane, held: &Held<'_>, new: &str) -> Result<(), Failure> {
        let told = held.leave_alone(lane, &News::Behind { since: new.into() });
        if !matches!(told, Ok(Telling::Before)) {
            held.log();
        }
        told.map(drop)
    }

    fn may_move(ctx: &Ctx, key: &str, by: By) -> Result<bool, Failure> {
        match by {
            By::Press => Ok(true),
            By::Check | By::Job => Act::on_its_card(ctx, key, REBASE_SWITCH),
        }
    }

    fn behind(&self, other: &Picture, heads: BaseHeads<'_>) -> Result<bool, Failure> {
        let (repo, _) =
            Rebase::repo_of(self.rebases.state_dir, &other.key, Some(self.rebases.host))?;
        let clone = self
            .rebases
            .checkouts()
            .clone_fetch(&repo, &[&other.branch])
            .map_err(prw_types::failure::usage)?;
        let holds = |sha: &str| self.rebases.git.is_ancestor(&clone, sha, other.head_str());
        Ok(!holds(heads.new) && RebasedFrom::stood_on(heads.old, holds).is_some())
    }
}
