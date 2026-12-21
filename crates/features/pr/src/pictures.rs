use std::any::Any;
use std::collections::HashSet;

use prw_core::table::Who;
use prw_store::decision::{Change, Move};
use prw_store::door::{self, Moved};
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;

use crate::engine::{Answer, Ctx, Start, HELD_ASKED, PR};
use crate::fact::Fact;
use crate::jobs::Job;
use crate::picture::Picture;
use crate::pr::{Pr, LEGACY_WAITS_FOR_GITHUB};
use crate::request::PullRequest;
use crate::rules::pictures::{PictureAction, PictureSnap, PicturesRule};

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
        let mut skipped = Vec::with_capacity(self.0.len());
        for picture in self.0 {
            if crate::replaced::Replaced::of(&picture.key).read_before_push(ctx, picture)? {
                skipped.push(true);
                continue;
            }
            skipped.push(false);
            let facts = serde_json::to_string(picture)
                .map_err(|why| prw_types::failure::usage(why.to_string()))?;
            keep::Keep::on(ctx.conn).put_picture(PR, &picture.key, ctx.now, &facts)?;
            ctx.pictures.replace(&picture.key, picture.clone());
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
        }
        let mut answers = Vec::with_capacity(self.0.len());
        for (picture, skip) in self.0.iter().zip(skipped) {
            let has_job =
                skip || ran_at_read.contains(&picture.key) || ctx.reg.is_running(&picture.key);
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
        let held_asked = keep::Keep::on(ctx.conn).note_get(HELD_ASKED, key)?;
        let state_ended = ctx
            .table()?
            .state(&pr.kept().state)
            .is_some_and(|def| def.end);
        let verdict = PicturesRule::decide_settle(&PictureSnap {
            key,
            state,
            state_ended,
            version: pr.version(),
            picture: &derived,
            held_asked: held_asked.as_deref(),
            table: ctx.table()?,
        });
        answer.waits = verdict.waits;
        let moved = Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &verdict.decision.changes)
        .map_err(ShellError::into_failure)?;
        if let Some(Moved::Moved { job, .. }) = moved.into_iter().next() {
            if let Some(PictureAction::Entered(to)) = verdict.decision.actions.first().copied() {
                answer.state = to.id().into();
                answer.moved = true;
                answer.start = Job::kind_in(to).map(|kind| Start { kind, job });
                pr.entered(ctx, to)?;
                PullRequest::take_waiting(ctx, key, &mut answer)?;
            }
        }
        Ok(answer)
    }

    fn first_sight(ctx: &mut Ctx, picture: &Picture) -> Result<Option<Answer>, Failure> {
        let Some(first) = PicturesRule::first_sight(picture) else {
            return Ok(None);
        };
        let change = Change::Move(Move {
            tbl: PR,
            key: picture.key.clone(),
            event: first.event.as_str(),
            by: Who::Check,
            why: first.event.as_str().into(),
            job_kind: Job::kind_in(first.to),
            read: 0,
        });
        let moved = Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &[change])
        .map_err(ShellError::into_failure)?;
        let mut answer = Answer::new(&picture.key, first.to.id());
        if let Some(Moved::Moved { job, .. }) = moved.into_iter().next() {
            answer.moved = true;
            answer.start = Job::kind_in(first.to).map(|kind| Start { kind, job });
        }
        Ok(Some(answer))
    }
}

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
