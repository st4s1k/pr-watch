use std::any::Any;
use std::collections::HashSet;

use prw_core::table::Who;
use prw_store::{door, keep};
use prw_types::failure::Failure;

use crate::engine::{Answer, Ctx, Waits, HELD_ASKED, PR};
use crate::event::PrEvent;
use crate::fact::Fact;
use crate::picture::Picture;
use crate::pr::{Pr, LEGACY_WAITS_FOR_GITHUB};
use crate::request::PullRequest;

enum CheckMove {
    Merged,
    Closed,
    Drafted,
}

impl CheckMove {
    fn of(picture: &Picture, state: Pr) -> Option<CheckMove> {
        if picture.merged {
            Some(CheckMove::Merged)
        } else if picture.closed {
            Some(CheckMove::Closed)
        } else if picture.flags.draft
            && !picture.mine
            && !matches!(state, Pr::Draft | Pr::Held)
            && !state.has_ended()
        {
            Some(CheckMove::Drafted)
        } else {
            None
        }
    }

    fn to(&self) -> Pr {
        match self {
            CheckMove::Merged => Pr::Merged,
            CheckMove::Closed => Pr::Closed,
            CheckMove::Drafted => Pr::Draft,
        }
    }
}

pub const MERGED_NOTE: &str = "ticket-merged";

pub struct Pictures<'a>(&'a [Picture]);

impl<'a> Pictures<'a> {
    pub fn of(pictures: &'a [Picture]) -> Pictures<'a> {
        Pictures(pictures)
    }

    pub fn apply(&self, ctx: &mut Ctx) -> Result<Vec<Answer>, Failure> {
        self.apply_beside(ctx, &HashSet::new())
    }

    pub fn apply_beside(
        &self,
        ctx: &mut Ctx,
        ran_at_read: &HashSet<String>,
    ) -> Result<Vec<Answer>, Failure> {
        let mut answers = Vec::new();
        for picture in self.0 {
            if crate::replaced::Replaced::of(&picture.key).read_before_push(ctx, picture)? {
                answers.push(Self::as_kept(ctx, &picture.key)?);
                continue;
            }
            let facts = serde_json::to_string(picture)
                .map_err(|why| prw_types::failure::usage(why.to_string()))?;
            keep::Keep::on(ctx.conn).put_picture(PR, &picture.key, ctx.now, &facts)?;
            if picture.mine && picture.merged {
                if let Some(ref ticket) = picture.ticket {
                    keep::Keep::on(ctx.conn).note_put(
                        MERGED_NOTE,
                        ticket.as_str(),
                        &picture.key,
                    )?;
                }
            }
            crate::waits::Mark::clear_closed(ctx.conn, picture)?;
            if picture.merged || picture.closed || !picture.flags.draft {
                Picture::end_app_draft(ctx.conn, &picture.key, !picture.merged && !picture.closed)?;
            }
            crate::commentbefore::CommentBefore::forget_closed(ctx.conn, picture)?;
            let has_job = ran_at_read.contains(&picture.key) || ctx.reg.is_running(&picture.key);
            answers.push(if has_job {
                Self::as_kept(ctx, &picture.key)?
            } else {
                Self::settle(ctx, picture)?
            });
        }
        for key in PullRequest::open_keys(ctx)? {
            if let Some(answer) = answers.iter_mut().find(|answer| answer.key == key) {
                answer.parked =
                    door::Kept::read(ctx.conn, PR, &key)?.is_some_and(|kept| kept.parked);
            }
        }
        Ok(answers)
    }

    pub fn found(slot: &mut dyn Any) -> &mut [Picture] {
        slot.downcast_mut::<Vec<Picture>>()
            .map_or(&mut [], Vec::as_mut_slice)
    }

    fn as_kept(ctx: &Ctx, key: &str) -> Result<Answer, Failure> {
        let state = door::Kept::read(ctx.conn, PR, key)?.map(|kept| kept.state);
        Ok(Answer::new(key, &state.unwrap_or_default()))
    }

    fn settle(ctx: &mut Ctx, picture: &Picture) -> Result<Answer, Failure> {
        let key = picture.key.as_str();
        let kept = door::Kept::read(ctx.conn, PR, key)?;
        if kept
            .as_ref()
            .is_some_and(|row| row.state == LEGACY_WAITS_FOR_GITHUB)
        {
            door::Kept::rename_state(
                ctx.conn,
                PR,
                key,
                LEGACY_WAITS_FOR_GITHUB,
                Pr::WaitsForApproval.id(),
            )?;
        }
        let seen_before = kept.is_some();
        let mut answer = if seen_before {
            Answer::new(key, "")
        } else {
            match Self::first_sight(ctx, picture)? {
                Some(answer) => answer,
                None => return Ok(Answer::new(key, "none")),
            }
        };
        let pr = PullRequest::load(ctx, key)?;
        let state = pr.state();
        answer.state = pr.id().into();
        crate::moves::Moves::of(key).settle_by_head(ctx, picture.head_str())?;
        let mut derived = ctx.picture(key)?;
        if !seen_before && state.is_waiting() {
            derived.reviewed_now = Some(true);
        }
        derived.last_fact = Fact::first(&derived).checked(ctx.conn, key, pr.kept().since)?;
        derived.talk.owner_gone = state.ends_with_its_owner()
            && pr.owner_gone(
                ctx,
                derived
                    .ticket
                    .as_ref()
                    .map_or("", prw_types::TicketKey::as_str),
            )?;
        let step = match CheckMove::of(&derived, state) {
            Some(end)
                if !ctx
                    .table()?
                    .state(&pr.kept().state)
                    .is_some_and(|def| def.end) =>
            {
                Some((end.to(), Who::Check))
            }
            Some(_) => None,
            None if state == Pr::Draft => ready(&derived).map(|to| (to, Who::Check)),
            None if state == Pr::Closed => Some((reopened(&derived), Who::Check)),
            None if state == Pr::Held => Self::release_held(ctx, key, &derived)?,
            None => pr.moved_by(&derived).map(|to| (to, Who::App)),
        };
        if step.is_none() && state.awaits_second_check(&derived) {
            answer.waits = Waits::SecondCheck;
        }
        if let Some((to, who)) = step {
            if state == Pr::Held && to == Pr::InReview {
                keep::Keep::on(ctx.conn).note_del(HELD_ASKED, key)?;
            }
            let why = if to == Pr::YourCall {
                "its session ended and the change you asked for is not staged".to_string()
            } else {
                format!("{} read in the picture", PrEvent::entering(to).as_str())
            };
            let moved = pr.enter(ctx, to, who, &why)?;
            answer.state = moved.state;
            answer.moved = answer.moved || moved.moved;
            answer.start = moved.start;
            PullRequest::take_waiting(ctx, key, &mut answer)?;
        }
        Ok(answer)
    }

    fn release_held(
        ctx: &mut Ctx,
        key: &str,
        picture: &Picture,
    ) -> Result<Option<(Pr, Who<'static>)>, Failure> {
        let requested = picture.flags.review_requested || picture.team_ask.team_requested;
        let kept = keep::Keep::on(ctx.conn).note_get(HELD_ASKED, key)?;
        if requested && kept.as_deref() == Some("0") {
            return Ok(Some((Pr::InReview, Who::Check)));
        }
        let asked = if requested { "1" } else { "0" };
        if kept.as_deref() != Some(asked) {
            keep::Keep::on(ctx.conn).note_put(HELD_ASKED, key, asked)?;
        }
        Ok(None)
    }

    fn first_sight(ctx: &mut Ctx, picture: &Picture) -> Result<Option<Answer>, Failure> {
        if picture.merged || picture.closed {
            return Ok(None);
        }
        let (first, to) = if picture.your_draft() {
            (PrEvent::SeenDraft, Pr::Draft)
        } else if picture.checks_pending() {
            (PrEvent::ChecksRunning, Pr::ChecksRunning)
        } else if picture.mine && picture.ready_to_merge() {
            (PrEvent::ReadyToMerge, Pr::ReadyToMerge)
        } else if picture.reviewed() || picture.mine {
            (PrEvent::SeenReviewed, Pr::WaitsForApproval)
        } else {
            (PrEvent::SeenOpen, Pr::WaitsForApproval)
        };
        PullRequest::first_seen(ctx, &picture.key, first, to).map(Some)
    }
}

fn reopened(picture: &Picture) -> Pr {
    if picture.your_draft() {
        Pr::Draft
    } else {
        Pr::InReview
    }
}

fn ready(picture: &Picture) -> Option<Pr> {
    (!picture.flags.draft).then(|| left_draft(picture))
}

pub(crate) fn left_draft(picture: &Picture) -> Pr {
    if picture.mine && !picture.reviewed() {
        Pr::InReview
    } else if picture.checks_pending() {
        Pr::ChecksRunning
    } else if picture.mine && picture.ready_to_merge() && picture.merge_flags.hold {
        Pr::ReadyToMerge
    } else {
        Pr::WaitsForApproval
    }
}

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
