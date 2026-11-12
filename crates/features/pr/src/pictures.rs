//! `prw state pictures`: every PR's whole picture in one call. Each is kept as the latest; a check sends only Merged
//! and Closed as moves, a draft's leaving Draft once it is ready, and the first state of a PR it sees for the first
//! time; the rest is what the state takes now.
use std::any::Any;

use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{door, keep};

use crate::engine::{Answer, Ctx, PR};
use crate::event::PrEvent;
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

/// Keep the pictures and settle each key. Then every key past its state's time limit parks with one line.
pub fn apply(ctx: &mut Ctx, pictures: &[Picture]) -> Result<Vec<Answer>, Failure> {
    let mut answers = Vec::new();
    for picture in pictures {
        if crate::replaced::Replaced::of(&picture.key).read_before_push(ctx, picture)? {
            let state = door::read(ctx.conn, PR, &picture.key)?.map(|kept| kept.state);
            answers.push(Answer::new(&picture.key, &state.unwrap_or_default()));
            continue;
        }
        let facts =
            serde_json::to_string(picture).map_err(|why| prw_core::wire::usage(why.to_string()))?;
        keep::put_picture(ctx.conn, PR, &picture.key, ctx.now, &facts)?;
        if picture.mine && picture.merged && !picture.ticket.is_empty() {
            keep::note_put(ctx.conn, MERGED_NOTE, &picture.ticket, &picture.key)?;
        }
        crate::waits::closed(ctx.conn, picture)?;
        answers.push(settle(ctx, picture)?);
    }
    for key in open_keys(ctx)? {
        let parked = ctx.park_if_overdue(&key)?;
        if let Some(answer) = answers.iter_mut().find(|answer| answer.key == key) {
            answer.parked =
                parked || door::read(ctx.conn, PR, &key)?.is_some_and(|kept| kept.parked);
        }
    }
    Ok(answers)
}

/// The PR keys with a state that has not ended.
pub fn open_keys(ctx: &Ctx) -> Result<Vec<String>, Failure> {
    let table = ctx.table()?;
    Ok(door::list(ctx.conn, ctx.reg, Some(PR))?
        .into_iter()
        .filter(|kept| table.state(&kept.state).is_some_and(|state| !state.end))
        .map(|kept| kept.key)
        .collect())
}

/// The pictures a check read, out of the slot its `Round` carries them in (`Ctx::round` puts them there). A slot that
/// holds no pictures gives none.
pub fn found(slot: &mut dyn Any) -> &mut [Picture] {
    slot.downcast_mut::<Vec<Picture>>()
        .map_or(&mut [], Vec::as_mut_slice)
}

fn settle(ctx: &mut Ctx, picture: &Picture) -> Result<Answer, Failure> {
    let key = picture.key.as_str();
    let seen_before = door::read(ctx.conn, PR, key)?.is_some();
    let mut answer = if seen_before {
        Answer::new(key, "")
    } else {
        match first_sight(ctx, picture)? {
            Some(answer) => answer,
            None => return Ok(Answer::new(key, "none")),
        }
    };
    let pr = PullRequest::load(ctx, key)?;
    let state = pr.state();
    answer.state = pr.id().into();
    crate::moves::settle_by_head(ctx, key, &picture.head)?;
    let mut derived = ctx.picture(key)?;
    if !seen_before && state == Pr::WaitsForGitHub {
        derived.reviewed_now = Some(true);
    }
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
        None => pr.takes(&derived).map(|to| (to, Who::App)),
    };
    if let Some((to, who)) = step {
        let why = format!("{} read in the picture", PrEvent::entering(to).as_str());
        let moved = pr.enter(ctx, to, who, &why)?;
        answer.state = moved.state;
        answer.moved = answer.moved || moved.moved;
        answer.start = moved.start;
        crate::done::take_waiting(ctx, key, &mut answer)?;
    }
    Ok(answer)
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
    if picture.draft {
        None
    } else if picture.mine && !picture.reviewed() {
        Some(Pr::InReview)
    } else {
        Some(Pr::WaitsForGitHub)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_gives_the_pictures_it_holds_to_change_and_any_other_thing_gives_none() {
        let mut read = vec![Picture::default()];
        found(&mut read)[0].behind_main = true;
        assert!(read[0].behind_main);
        assert!(found(&mut ()).is_empty());
    }
}
