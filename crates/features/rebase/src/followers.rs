use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::fixsession::FixSession;
use prw_push::rebasedfrom::RebasedFrom;
use prw_sessions::owner::Looked;
use prw_store::keep::Keep;
use prw_store::pass::Pass;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::PrNumber;

use crate::act::{Act, REBASE_SWITCH};
use crate::baseheads::BaseHeads;
use crate::conflict::ConflictJob;
use crate::rebase::{By, Ran, Rebase};
use crate::rebases::Rebases;
use crate::rules::act::ActRule;
use crate::told::{Held, Holder, News, Onto, Telling};
use crate::waiting::Waiting;

const LEFT_FOR_REVIEW: &str = "left-for-review";

enum Hold<'a> {
    Yours(Box<Held<'a>>),
    AtWork,
    UnderReview,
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
        let at_work = lane.read(|ctx| ctx.reg.is_running(&other.key))?
            || lane.read(|ctx| Self::is_being_fixed(ctx, &other.key))??
            || conflict.goes_on(lane, other)?;
        if at_work {
            return Ok(Hold::AtWork);
        }
        let review = lane.read(|ctx| Pass::kept(ctx.conn, &other.key))??;
        Ok(if review.is_some_and(Pass::works_on_the_head) {
            Hold::UnderReview
        } else {
            Hold::Free
        })
    }

    fn is_being_fixed(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(PullRequest::load(ctx, key)?.is_fixing() && FixSession(key).lives(ctx)?)
    }

    fn of(ctx: &Ctx, below: &Picture) -> Vec<Picture> {
        PullRequest::open_keys(ctx)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|key| Picture::kept_on(ctx.conn, &ctx.pictures, &key))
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
        let (heads, above) = lane.read(|ctx| {
            let below = ctx.picture(key)?;
            Ok::<_, Failure>((BaseHeads::of(ctx, &below)?, Self::of(ctx, &below)))
        })??;
        for other in above.iter().filter(|other| other.head_str() != heads.new) {
            if let Err(failed) = self.one_in(lane, other, &heads, by) {
                log::action(&format!("{}: {}", other.key, failed.line));
            }
        }
        Ok(())
    }

    fn one_in(
        &self,
        lane: &impl CtxLane,
        other: &Picture,
        heads: &BaseHeads,
        by: By,
    ) -> Result<(), Failure> {
        let Some(stood_on) = heads.left_under(self.rebases, other)? else {
            return Ok(());
        };
        let free = match self.hold_on(lane, other)? {
            Hold::Yours(held) => {
                let news = News::Behind {
                    since: heads.new.clone(),
                    onto: Some(Onto {
                        base: other.base.clone(),
                        stood_on: Some(stood_on),
                    }),
                };
                return Self::leave_alone(lane, &held, &news);
            }
            Hold::AtWork => false,
            Hold::UnderReview => {
                Self::leave_for_review(lane, &other.key, &heads.new)?;
                false
            }
            Hold::Free => lane.read(|ctx| Self::may_move(ctx, &other.key, by))??,
        };
        if free {
            return self.move_one(lane, &other.key, heads, by);
        }
        match by {
            By::Press | By::EarlierPress => Self::wait(lane, &other.key, heads.below),
            By::Check | By::Job => Ok(()),
        }
    }

    fn move_one(
        &self,
        lane: &impl CtxLane,
        key: &str,
        heads: &BaseHeads,
        by: By,
    ) -> Result<(), Failure> {
        let (above, below) = (key.to_string(), heads.below);
        let why = format!(
            "#{below} rebased: its own commits move onto {}",
            Rebase::short(&heads.new)
        );
        lane.write(move |ctx| PullRequest::load(ctx, &above)?.fall_behind(ctx, Who::App, &why))??;
        let ran = self.rebases.run_under_in(lane, key, None, by, false)?;
        match ran {
            Ran::Done(_, "rebased") => {
                if Self::stop_waiting(lane, key)? {
                    log::action(&format!(
                        "{key}: moved onto #{below}'s new head, as your Rebase now asked"
                    ));
                }
                Ok(())
            }
            Ran::Done(_, "conflict" | "already on its base") => {
                Self::stop_waiting(lane, key).map(drop)
            }
            Ran::Done(..) | Ran::Waits(_) | Ran::Skipped(_) => Ok(()),
        }
    }

    fn wait(lane: &impl CtxLane, key: &str, below: PrNumber) -> Result<(), Failure> {
        let above = key.to_string();
        if lane.write(move |ctx| Waiting { above: &above }.begin(ctx.conn, below))?? {
            log::action(&format!(
                "{key}: cannot move now, it moves onto #{below}'s new head once it can"
            ));
        }
        Ok(())
    }

    fn stop_waiting(lane: &impl CtxLane, key: &str) -> Result<bool, Failure> {
        let above = key.to_string();
        if lane
            .read(|ctx| Waiting { above: key }.below(ctx.conn))??
            .is_none()
        {
            return Ok(false);
        }
        lane.write(move |ctx| Waiting { above: &above }.end(ctx.conn))??;
        Ok(true)
    }

    pub(crate) fn move_waiting(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let waiting = Waiting::keys(ctx.conn)?;
        PullRequest::each(ctx, &waiting, |ctx, key| self.move_one_waiting(ctx, key))
    }

    fn move_one_waiting(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let Some(below) = Self::waits_for(ctx, key)? else {
            return Waiting { above: key }.end(ctx.conn);
        };
        let other = ctx.picture(key)?;
        let is_free = !ctx.reg.is_running(&below.key)
            && matches!(self.hold_on(&DirectCtx::on(ctx), &other)?, Hold::Free)
            && Self::may_move(ctx, key, By::EarlierPress)?;
        if !is_free {
            return Ok(());
        }
        let heads = BaseHeads::of(ctx, &below)?;
        if heads.left_under(self.rebases, &other)?.is_none() {
            return Waiting { above: key }.end(ctx.conn);
        }
        self.move_one(&DirectCtx::on(ctx), key, &heads, By::EarlierPress)
    }

    fn waits_for(ctx: &Ctx, key: &str) -> Result<Option<Picture>, Failure> {
        let noted = Waiting { above: key }.below(ctx.conn)?;
        if !PullRequest::read(ctx, key)?.is_some_and(|pr| pr.is_open()) {
            return Ok(None);
        }
        let base = Rebase::base_of(ctx, &ctx.picture(key)?)?;
        Ok(base
            .map(|(_, below)| below)
            .filter(|below| Some(PrKey::parts_of(&below.key).1) == noted))
    }

    fn leave_alone(lane: &impl CtxLane, held: &Held<'_>, news: &News) -> Result<(), Failure> {
        let told = held.leave_alone(lane, news);
        if !matches!(told, Ok(Telling::Before)) {
            held.log();
        }
        told.map(drop)
    }

    fn leave_for_review(lane: &impl CtxLane, key: &str, new: &str) -> Result<(), Failure> {
        let (pr, head) = (key.to_string(), new.to_string());
        let first = lane
            .write(move |ctx| Keep::on(ctx.conn).note_claim(LEFT_FOR_REVIEW, &pr, &head))??
            .is_some();
        if first {
            log::action(&format!(
                "{key}: left where it is while its private review runs"
            ));
        }
        Ok(())
    }

    fn may_move(ctx: &Ctx, key: &str, by: By) -> Result<bool, Failure> {
        let state = || PullRequest::load(ctx, key).map(|pr| pr.state());
        match by {
            By::Press => Ok(ActRule::may_fall_behind(state()?, ctx.table()?)),
            By::EarlierPress => {
                let staged_fixes = ctx.picture(key)?.staged.fixes;
                Ok(
                    ActRule::may_move_by_an_earlier_press(state()?, staged_fixes, ctx.table()?)
                        && Rebases::waits(ctx, key)?.is_none(),
                )
            }
            By::Check | By::Job => {
                Ok(state()? != Pr::YourCall && Act::on_its_card(ctx, key, REBASE_SWITCH)?)
            }
        }
    }
}
