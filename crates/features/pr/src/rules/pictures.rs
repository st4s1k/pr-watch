use prw_core::table::{TableDef, Who};
use prw_store::decision::{Change, Decision, Move};

use crate::engine::{Waits, HELD_ASKED, PR};
use crate::event::PrEvent;
use crate::fact::Fact;
use crate::jobs::Job;
use crate::picture::Picture;
use crate::pr::Pr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckMove {
    Merged,
    Closed,
    Drafted,
}

impl CheckMove {
    pub fn of(picture: &Picture, state: Pr) -> Option<CheckMove> {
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

    pub fn to(self) -> Pr {
        match self {
            CheckMove::Merged => Pr::Merged,
            CheckMove::Closed => Pr::Closed,
            CheckMove::Drafted => Pr::Draft,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureAction {
    Entered(Pr),
    TakeWaiting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirstSight {
    pub event: PrEvent,
    pub to: Pr,
}

pub struct PictureSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub state_ended: bool,
    pub version: i64,
    pub picture: &'a Picture,
    pub held_asked: Option<&'a str>,
    pub table: &'a TableDef,
}

#[derive(Debug, PartialEq)]
pub struct SettleVerdict {
    pub decision: Decision<PictureAction>,
    pub state: &'static str,
    pub waits: Waits,
}

pub struct PicturesRule;

impl PicturesRule {
    pub fn first_sight(picture: &Picture) -> Option<FirstSight> {
        if picture.merged || picture.closed {
            return None;
        }
        let (event, to) = if picture.your_draft() {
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
        Some(FirstSight { event, to })
    }

    pub fn decide_first_sight(picture: &Picture) -> Option<Decision<Pr>> {
        let first = Self::first_sight(picture)?;
        Some(Decision {
            changes: vec![Change::Move(Move {
                tbl: PR,
                key: picture.key.clone(),
                event: first.event.as_str(),
                by: Who::Check,
                why: first.event.as_str().into(),
                job_kind: Job::kind_in(first.to),
                read: 0,
            })],
            actions: vec![first.to],
        })
    }

    pub fn decide_release_held(
        key: &str,
        picture: &Picture,
        held_asked: Option<&str>,
    ) -> (Option<(Pr, Who<'static>)>, Option<Change>) {
        let requested = picture.flags.review_requested || picture.team_ask.team_requested;
        if requested && held_asked == Some("0") {
            return (Some((Pr::InReview, Who::Check)), None);
        }
        let asked = if requested { "1" } else { "0" };
        let change = (held_asked != Some(asked)).then(|| Change::NoteText {
            kind: HELD_ASKED,
            key: key.to_string(),
            value: asked.to_string(),
        });
        (None, change)
    }

    pub fn decide_settle(snap: &PictureSnap<'_>) -> SettleVerdict {
        let mut decision = Decision::default();
        let state = snap.state;
        let mut step: Option<(Pr, Who<'static>)> = None;
        match CheckMove::of(snap.picture, state) {
            Some(end) if !snap.state_ended => step = Some((end.to(), Who::Check)),
            Some(_) => {}
            None if state == Pr::Draft => {
                step = Self::ready(snap.picture).map(|to| (to, Who::Check));
            }
            None if state == Pr::Closed => step = Some((Self::reopened(snap.picture), Who::Check)),
            None if state == Pr::Held => {
                let (next, note) =
                    Self::decide_release_held(snap.key, snap.picture, snap.held_asked);
                if let Some(change) = note {
                    decision.changes.push(change);
                }
                step = next;
            }
            None => {
                if Fact::first(snap.picture) != Fact::Unsure {
                    step = state.moved_by(snap.picture).map(|to| (to, Who::App));
                }
            }
        }
        let waits = if step.is_none() && state.awaits_second_check(snap.picture) {
            Waits::SecondCheck
        } else {
            Waits::Nothing
        };
        if let Some((to, who)) = step {
            if state == Pr::Held && to == Pr::InReview {
                decision.changes.push(Change::Clear {
                    kind: HELD_ASKED,
                    key: snap.key.to_string(),
                });
            }
            let event = PrEvent::between(snap.table, state.id(), to.id(), who)
                .unwrap_or_else(|| PrEvent::entering(to));
            let why = if to == Pr::YourCall {
                "its session ended and the change you asked for is not staged".to_string()
            } else {
                format!("{} read in the picture", PrEvent::entering(to).as_str())
            };
            decision.changes.push(Change::Move(Move {
                tbl: PR,
                key: snap.key.to_string(),
                event: event.as_str(),
                by: who,
                why,
                job_kind: Job::kind_in(to),
                read: snap.version,
            }));
            decision.actions.push(PictureAction::Entered(to));
            decision.actions.push(PictureAction::TakeWaiting);
        }
        SettleVerdict {
            decision,
            state: state.id(),
            waits,
        }
    }

    pub fn reopened(picture: &Picture) -> Pr {
        if picture.your_draft() {
            Pr::Draft
        } else {
            Pr::InReview
        }
    }

    pub fn ready(picture: &Picture) -> Option<Pr> {
        (!picture.flags.draft).then(|| Self::left_draft(picture))
    }

    pub fn left_draft(picture: &Picture) -> Pr {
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
}

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
