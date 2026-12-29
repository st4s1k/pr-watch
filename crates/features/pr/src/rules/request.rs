use prw_core::table::{TableDef, Who};
use prw_store::checkouts;
use prw_store::decision::{Change, Decision, Move};
use prw_store::keep::Done;
use prw_types::failure::{refused, usage, Failure};

use crate::engine::{Answer, Start, HELD_ASKED, PR, STOPPED_FROM};
use crate::event::PrEvent;
use crate::fact::Fact;
use crate::jobs::Job;
use crate::picture::Picture;
use crate::pr::{def, Pr, STOPPABLE};
use crate::rules::pictures::PicturesRule;

#[derive(Clone, Debug, PartialEq)]
pub enum RequestAction {
    Entered(Pr),
    TakeWaiting,
    PutChange {
        key: String,
        why: String,
        now: i64,
    },
    PutDone {
        key: String,
        job: String,
        word: String,
        taken: bool,
        now: i64,
    },
    StartJob(Start),
    SayWhy(String),
}

pub struct EnterSnap<'a> {
    pub key: &'a str,
    pub from: Pr,
    pub to: Pr,
    pub who: Who<'static>,
    pub why: &'a str,
    pub version: i64,
    pub table: &'a TableDef,
}

pub struct StopSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub gate_resume: Option<Pr>,
    pub version: i64,
    pub table: &'a TableDef,
}

pub struct ResumeSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub left: Option<Pr>,
    pub version: i64,
    pub table: &'a TableDef,
}

pub struct SettledCallSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub why: &'a str,
    pub version: i64,
    pub picture: &'a Picture,
    pub table: &'a TableDef,
}

pub struct QuietSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub version: i64,
    pub picture: &'a Picture,
    pub table: &'a TableDef,
}

pub struct ReleaseHeldSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub version: i64,
    pub who: Who<'static>,
    pub why: &'a str,
    pub table: &'a TableDef,
}

pub struct PushNowSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub job: &'a str,
    pub version: i64,
    pub why: &'a str,
    pub table: &'a TableDef,
}

pub struct MarkReadySnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub version: i64,
    pub picture: &'a Picture,
    pub why: &'a str,
    pub table: &'a TableDef,
}

pub struct AskChangeSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub state_word: &'a str,
    pub version: i64,
    pub picture: &'a Picture,
    pub why: &'a str,
    pub now: i64,
    pub table: &'a TableDef,
}

pub struct DoneSnap<'a> {
    pub key: &'a str,
    pub state: Pr,
    pub state_word: &'a str,
    pub kept_job: &'a str,
    pub version: i64,
    pub word: &'a str,
    pub job: &'a str,
    pub because: Option<&'a str>,
    pub done_state: Done,
    pub picture: &'a Picture,
    pub now: i64,
    pub table: &'a TableDef,
}

#[derive(Debug, PartialEq)]
pub enum DoneVerdict {
    AlreadyDone(Answer),
    KeptWaiting(Answer),
    Move {
        to: Pr,
        decision: Decision<RequestAction>,
    },
}

pub struct RequestRule;

impl RequestRule {
    pub fn enter(snap: &EnterSnap<'_>) -> Decision<RequestAction> {
        let event = PrEvent::between(snap.table, snap.from.id(), snap.to.id(), snap.who)
            .unwrap_or_else(|| PrEvent::entering(snap.to));
        Decision {
            changes: vec![Change::Move(Move {
                tbl: PR,
                key: snap.key.to_string(),
                event: event.as_str(),
                by: snap.who,
                why: snap.why.to_string(),
                job_kind: Job::kind_in(snap.to),
                read: snap.version,
            })],
            actions: vec![RequestAction::Entered(snap.to)],
        }
    }

    pub fn stop(snap: &StopSnap<'_>) -> Result<Decision<RequestAction>, Failure> {
        if !STOPPABLE.contains(&snap.state) {
            return Err(refused(format!(
                "only Fixing, Conflicts with main, Check failing, Reworking and Waiting for gate stop; it is {}",
                def(snap.state).word
            )));
        }
        let mut decision = Self::enter(&EnterSnap {
            key: snap.key,
            from: snap.state,
            to: Pr::Stopped,
            who: Who::You,
            why: "stopped by you",
            version: snap.version,
            table: snap.table,
        });
        let stopped_from = if snap.state == Pr::WaitingForGate {
            snap.gate_resume
        } else {
            Some(snap.state)
        };
        let note = match stopped_from {
            Some(from) => Change::NoteText {
                kind: STOPPED_FROM,
                key: snap.key.to_string(),
                value: from.id().to_string(),
            },
            None => Change::Clear {
                kind: STOPPED_FROM,
                key: snap.key.to_string(),
            },
        };
        decision.changes.insert(0, note);
        Ok(decision)
    }

    pub fn resume(snap: &ResumeSnap<'_>) -> Result<(Pr, Decision<RequestAction>), Failure> {
        if !matches!(snap.state, Pr::Stopped | Pr::WaitingForGate) {
            return Err(refused(format!(
                "{} is {}: not stopped",
                snap.key,
                def(snap.state).word
            )));
        }
        let left = snap
            .left
            .ok_or_else(|| refused(format!("{} has no state to resume to", snap.key)))?;
        let decision = Self::enter(&EnterSnap {
            key: snap.key,
            from: snap.state,
            to: left,
            who: Who::You,
            why: "resumed by you",
            version: snap.version,
            table: snap.table,
        });
        Ok((left, decision))
    }

    pub fn leave_a_settled_call(snap: &SettledCallSnap<'_>) -> Decision<RequestAction> {
        if snap.state != Pr::YourCall
            || Job::of_call(snap.why).is_some()
            || snap.why.contains(checkouts::UNSAVED)
        {
            return Decision::default();
        }
        let fact = Fact::first(snap.picture);
        let nothing_open = matches!(
            fact,
            Fact::Unreviewed
                | Fact::ChecksRunning
                | Fact::ReadyToMerge
                | Fact::ReadyToMergeHeld
                | Fact::WaitsForApproval
        );
        if !nothing_open || snap.picture.called_for.is_some() {
            return Decision::default();
        }
        Self::enter(&EnterSnap {
            key: snap.key,
            from: snap.state,
            to: fact.state(),
            who: Who::App,
            why: "the handed change was marked done",
            version: snap.version,
            table: snap.table,
        })
    }

    pub fn move_to_quiet(
        snap: &QuietSnap<'_>,
    ) -> Result<(Option<Pr>, Decision<RequestAction>), Failure> {
        if snap.picture.mine {
            return Err(refused("your own PR does not move to Not reviewed by hand"));
        }
        if snap.state == Pr::Held {
            return Ok((None, Decision::default()));
        }
        let asked = snap.picture.flags.review_requested || snap.picture.team_ask.team_requested;
        let mut decision = Self::enter(&EnterSnap {
            key: snap.key,
            from: snap.state,
            to: Pr::Held,
            who: Who::You,
            why: "moved to Not reviewed by hand",
            version: snap.version,
            table: snap.table,
        });
        decision.changes.insert(
            0,
            Change::NoteText {
                kind: HELD_ASKED,
                key: snap.key.to_string(),
                value: if asked { "1" } else { "0" }.to_string(),
            },
        );
        Ok((Some(Pr::Held), decision))
    }

    pub fn release_held(snap: &ReleaseHeldSnap<'_>) -> Option<Decision<RequestAction>> {
        if snap.state != Pr::Held {
            return None;
        }
        let mut decision = Self::enter(&EnterSnap {
            key: snap.key,
            from: snap.state,
            to: Pr::InReview,
            who: snap.who,
            why: snap.why,
            version: snap.version,
            table: snap.table,
        });
        decision.changes.insert(
            0,
            Change::Clear {
                kind: HELD_ASKED,
                key: snap.key.to_string(),
            },
        );
        Some(decision)
    }

    pub fn push_now(snap: &PushNowSnap<'_>) -> (Option<Pr>, Decision<RequestAction>) {
        if snap.state == Pr::Pushing && Job::of_id(snap.job) == Some(Job::Push) {
            let start = Job::kind_in(Pr::Pushing).map(|kind| Start {
                kind,
                job: snap.job.to_string(),
            });
            return (
                None,
                Decision {
                    changes: Vec::new(),
                    actions: start.into_iter().map(RequestAction::StartJob).collect(),
                },
            );
        }
        (
            Some(Pr::Pushing),
            Self::enter(&EnterSnap {
                key: snap.key,
                from: snap.state,
                to: Pr::Pushing,
                who: Who::You,
                why: snap.why,
                version: snap.version,
                table: snap.table,
            }),
        )
    }

    pub fn mark_ready(snap: &MarkReadySnap<'_>) -> Option<(Pr, Decision<RequestAction>)> {
        if snap.state != Pr::Draft {
            return None;
        }
        let to = PicturesRule::left_draft(snap.picture);
        let decision = Self::enter(&EnterSnap {
            key: snap.key,
            from: snap.state,
            to,
            who: Who::You,
            why: snap.why,
            version: snap.version,
            table: snap.table,
        });
        Some((to, decision))
    }

    pub fn ask_change(
        snap: &AskChangeSnap<'_>,
    ) -> Result<(Option<Pr>, Decision<RequestAction>), Failure> {
        if snap.state.has_ended() {
            return Err(refused(format!(
                "{} is {}: nothing to change",
                snap.key, snap.state_word
            )));
        }
        let mut picture = snap.picture.clone();
        picture.talk.change_asked = true;
        if let Some(to) = snap.state.moved_by(&picture) {
            let mut decision = Self::enter(&EnterSnap {
                key: snap.key,
                from: snap.state,
                to,
                who: Who::App,
                why: "a change was asked",
                version: snap.version,
                table: snap.table,
            });
            decision.actions.insert(
                0,
                RequestAction::PutChange {
                    key: snap.key.to_string(),
                    why: snap.why.to_string(),
                    now: snap.now,
                },
            );
            return Ok((Some(to), decision));
        }
        let mut actions = vec![RequestAction::PutChange {
            key: snap.key.to_string(),
            why: snap.why.to_string(),
            now: snap.now,
        }];
        if Job::of(snap.state).is_some() {
            actions.push(RequestAction::SayWhy("waits for the owner's done".into()));
        }
        Ok((
            None,
            Decision {
                changes: Vec::new(),
                actions,
            },
        ))
    }

    pub fn done_because(snap: &DoneSnap<'_>) -> Result<DoneVerdict, Failure> {
        let outcome = Job::of_id(snap.job)
            .and_then(|kind| kind.outcome(snap.word))
            .ok_or_else(|| {
                let kind = snap.job.split('-').next().unwrap_or(snap.job);
                usage(format!(
                    "{} is a {kind} job and has no outcome {}",
                    snap.job, snap.word
                ))
            })?;
        let mut answer = Answer::new(snap.key, snap.state.id());
        match snap.done_state {
            Done::Taken => {
                answer.why = format!("{} was done already", snap.job);
                return Ok(DoneVerdict::AlreadyDone(answer));
            }
            Done::New | Done::Waiting => {}
        }
        if snap.kept_job != snap.job {
            answer.kept = true;
            answer.why = format!(
                "{} of {} waits for its turn: {} is {}{}",
                snap.word,
                snap.job,
                snap.key,
                snap.state_word,
                if snap.kept_job.is_empty() {
                    String::new()
                } else {
                    format!(" (job {})", snap.kept_job)
                }
            );
            return Ok(DoneVerdict::KeptWaiting(answer));
        }
        let to = snap.state.next(outcome, snap.picture).ok_or_else(|| {
            refused(format!(
                "{} does not end what {} runs",
                snap.word, snap.state_word
            ))
        })?;
        let who = if matches!(to, Pr::Merged | Pr::Closed) && snap.state != Pr::Merging {
            Who::Check
        } else {
            Who::App
        };
        let why = snap.because.map_or_else(
            || format!("{} done: {}", snap.job, snap.word),
            str::to_string,
        );
        let mut decision = Self::enter(&EnterSnap {
            key: snap.key,
            from: snap.state,
            to,
            who,
            why: &why,
            version: snap.version,
            table: snap.table,
        });
        decision.actions.push(RequestAction::PutDone {
            key: snap.key.to_string(),
            job: snap.job.to_string(),
            word: snap.word.to_string(),
            taken: true,
            now: snap.now,
        });
        decision.actions.push(RequestAction::TakeWaiting);
        Ok(DoneVerdict::Move { to, decision })
    }
}

#[cfg(test)]
#[path = "tests/request.rs"]
mod tests;
