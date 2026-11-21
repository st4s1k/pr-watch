//! `prw state pictures`: every PR's whole picture in one call. Each is kept as the latest; a check sends only Merged
//! and Closed as moves, a draft's leaving Draft once it is ready, and the first state of a PR it sees for the first
//! time; the rest is what the state takes now.
use std::any::Any;

use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{door, keep};

use crate::engine::{Answer, Ctx, PR};
use crate::event::PrEvent;
use crate::fact::Fact;
use crate::picture::Picture;
use crate::pr::Pr;
use crate::request::PullRequest;

/// A move a check may send.
enum CheckMove {
    Merged,
    Closed,
}

impl CheckMove {
    fn of(picture: &Picture) -> Option<CheckMove> {
        if picture.merged {
            Some(CheckMove::Merged)
        } else if picture.closed {
            Some(CheckMove::Closed)
        } else {
            None
        }
    }

    fn to(&self) -> Pr {
        match self {
            CheckMove::Merged => Pr::Merged,
            CheckMove::Closed => Pr::Closed,
        }
    }
}

/// The note of a ticket one PR of yours merged for, which outlives the PR's picture: its value is the PR's key.
pub const MERGED_NOTE: &str = "ticket-merged";

/// The pictures one check read, to keep.
pub struct Pictures<'a>(&'a [Picture]);

impl<'a> Pictures<'a> {
    pub fn of(pictures: &'a [Picture]) -> Pictures<'a> {
        Pictures(pictures)
    }

    /// Keep the pictures and settle each key; an answer says whether its key is parked.
    pub fn apply(&self, ctx: &mut Ctx) -> Result<Vec<Answer>, Failure> {
        let mut answers = Vec::new();
        for picture in self.0 {
            if crate::replaced::Replaced::of(&picture.key).read_before_push(ctx, picture)? {
                let state = door::Kept::read(ctx.conn, PR, &picture.key)?.map(|kept| kept.state);
                answers.push(Answer::new(&picture.key, &state.unwrap_or_default()));
                continue;
            }
            let facts = serde_json::to_string(picture)
                .map_err(|why| prw_core::wire::usage(why.to_string()))?;
            keep::Keep::on(ctx.conn).put_picture(PR, &picture.key, ctx.now, &facts)?;
            if picture.mine && picture.merged && !picture.ticket.is_empty() {
                keep::Keep::on(ctx.conn).note_put(MERGED_NOTE, &picture.ticket, &picture.key)?;
            }
            crate::waits::Mark::clear_closed(ctx.conn, picture)?;
            answers.push(Self::settle(ctx, picture)?);
        }
        for key in PullRequest::open_keys(ctx)? {
            if let Some(answer) = answers.iter_mut().find(|answer| answer.key == key) {
                answer.parked =
                    door::Kept::read(ctx.conn, PR, &key)?.is_some_and(|kept| kept.parked);
            }
        }
        Ok(answers)
    }

    /// The pictures a check read, out of the slot its `Round` carries them in (`Ctx::round` puts them there). A slot that
    /// holds no pictures gives none.
    pub fn found(slot: &mut dyn Any) -> &mut [Picture] {
        slot.downcast_mut::<Vec<Picture>>()
            .map_or(&mut [], Vec::as_mut_slice)
    }

    fn settle(ctx: &mut Ctx, picture: &Picture) -> Result<Answer, Failure> {
        let key = picture.key.as_str();
        let seen_before = door::Kept::read(ctx.conn, PR, key)?.is_some();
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
        crate::moves::Moves::of(key).settle_by_head(ctx, &picture.head)?;
        let mut derived = ctx.picture(key)?;
        if !seen_before && state == Pr::WaitsForGitHub {
            derived.reviewed_now = Some(true);
        }
        // This check is the read of the picture: the check before it is the earlier one. The note is of this stay, so a
        // move below voids it.
        derived.last_fact = Fact::first(&derived).checked(ctx.conn, key, pr.kept().since)?;
        let step = match CheckMove::of(&derived) {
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
            None => pr.moved_by(&derived).map(|to| (to, Who::App)),
        };
        if let Some((to, who)) = step {
            let why = format!("{} read in the picture", PrEvent::entering(to).as_str());
            let moved = pr.enter(ctx, to, who, &why)?;
            answer.state = moved.state;
            answer.moved = answer.moved || moved.moved;
            answer.start = moved.start;
            PullRequest::take_waiting(ctx, key, &mut answer)?;
        }
        Ok(answer)
    }

    /// A PR prw sees for the first time gets its first state from its facts, once: draft; reviewed (your review at the
    /// head, or your own PR's head at prw's first check: an empty db starts no burst of reviews); or open (it waits
    /// until a pass of it is queued).
    fn first_sight(ctx: &mut Ctx, picture: &Picture) -> Result<Option<Answer>, Failure> {
        if picture.merged || picture.closed {
            return Ok(None);
        }
        let (first, to) = if picture.draft {
            (PrEvent::SeenDraft, Pr::Draft)
        } else if picture.reviewed() || picture.mine {
            (PrEvent::SeenReviewed, Pr::WaitsForGitHub)
        } else {
            (PrEvent::SeenOpen, Pr::WaitsForGitHub)
        };
        PullRequest::first_seen(ctx, &picture.key, first, to).map(Some)
    }
}

/// A PR GitHub shows open again, closed by hand before, takes the state its picture gives: Draft or In review.
fn reopened(picture: &Picture) -> Pr {
    if picture.draft {
        Pr::Draft
    } else {
        Pr::InReview
    }
}

/// A draft GitHub now says is ready leaves Draft: yours never reviewed is reviewed, the rest waits for GitHub.
fn ready(picture: &Picture) -> Option<Pr> {
    (!picture.draft).then(|| left_draft(picture))
}

/// Where a draft goes once it is ready, by the picture: the one pick the check's read and your press on the card share.
pub(crate) fn left_draft(picture: &Picture) -> Pr {
    if picture.mine && !picture.reviewed() {
        Pr::InReview
    } else {
        Pr::WaitsForGitHub
    }
}

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
