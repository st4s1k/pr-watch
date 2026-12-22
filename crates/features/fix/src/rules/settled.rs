use prw_core::state::Event;
use prw_core::table::Who;
use prw_pr::item::{Item, ItemEvent};
use prw_pr::items::{FIXED_AT, ITEM, SAID};
use prw_store::decision::{Change, Decision, Move};
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};

use crate::items::SAID_AT;
use crate::settled::Outcome;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettleAction {
    EditUsed,
    ClosedRider(String),
}

pub struct CommitMessageSnap {
    pub about: bool,
    pub reworded: bool,
    pub moved: bool,
}

pub struct SettleThreadSnap {
    pub thread_id: String,
    pub outcome: Outcome,
    pub has_reply: bool,
    pub commit_message: CommitMessageSnap,
}

pub struct SettleItemSnap {
    pub key: String,
    pub id: String,
    pub kind: String,
    pub state: Option<Item>,
    pub word: String,
    pub version: i64,
    pub about_description: bool,
    pub edited_kept: bool,
    pub debate_to_you: Option<String>,
    pub said: String,
    pub rider: Option<RiderSnap>,
}

pub struct RiderSnap {
    pub id: String,
    pub state: Option<Item>,
    pub version: i64,
}

pub struct SettledRule;

impl SettledRule {
    pub fn is_answerable(state: Option<Item>) -> bool {
        matches!(
            state,
            Some(Item::Open | Item::Asked | Item::Debating | Item::Agreed)
        )
    }

    pub fn is_closable(state: Option<Item>) -> bool {
        matches!(state, Some(Item::Open | Item::Asked | Item::Debating))
    }

    pub fn is_open_finding(state: Option<Item>) -> bool {
        matches!(
            state,
            Some(Item::Open | Item::Asked | Item::Debating | Item::Agreed)
        ) || matches!(state, Some(Item::FixedLocally | Item::YourCall))
    }
    pub fn validate_request(
        outcome: Outcome,
        why: &str,
        asked_empty: bool,
        has_message: bool,
        owes_words: bool,
        key: &str,
    ) -> Result<(), Failure> {
        if why.is_empty() && matches!(outcome, Outcome::NoChange | Outcome::NotMine) {
            return Err(usage(
                "say why: ticket-workflow settled <repo> <pr> <id> <outcome> \"<why>\"",
            ));
        }
        if asked_empty {
            return Err(refused(format!("{key} has no open item to close")));
        }
        if has_message && outcome != Outcome::Fixed {
            return Err(usage("--message-file goes with fixed"));
        }
        if owes_words && outcome == Outcome::Fixed {
            return Err(refused(format!(
                "{key}: a fix on a PR that is ready for review can change what the story's status comment says. Add `--words <file>` (`#### Differs from the ticket`, `#### Not changed` or `#### Summary`, each with its changed lines), or `--words none`"
            )));
        }
        Ok(())
    }

    pub fn thread_word(snap: &SettleThreadSnap) -> Result<&'static str, Failure> {
        match snap.outcome {
            Outcome::Fixed => {
                if snap.commit_message.about
                    && !snap.commit_message.reworded
                    && !snap.commit_message.moved
                {
                    return Err(refused(format!(
                        "{} asks for the commit message: stage the new one with `--message-file <file>`, or say no-change with the why",
                        snap.thread_id
                    )));
                }
                Ok("fixed")
            }
            Outcome::NotMine if snap.has_reply => {
                Err(usage("not-mine drafts nothing: leave out --reply"))
            }
            Outcome::NoChange | Outcome::NotMine => Ok("not changed"),
            Outcome::NoCode => Err(refused(format!(
                "{} is a comment: say fixed, no-change or not-mine",
                snap.thread_id
            ))),
        }
    }

    pub fn said_note(outcome: Outcome, why: &str) -> String {
        if why.is_empty() {
            match outcome {
                Outcome::Fixed => "fixed",
                Outcome::NoCode => "no-code",
                Outcome::NoChange => "no-change",
                Outcome::NotMine => "not-mine",
            }
            .into()
        } else {
            why.into()
        }
    }

    pub fn decide_item(
        snap: &SettleItemSnap,
        outcome: Outcome,
        why: &str,
        job: &str,
        at: Option<&str>,
        now: i64,
    ) -> Result<(Decision<SettleAction>, String), Failure> {
        match outcome {
            Outcome::Fixed => Self::decide_fixed(snap, why, job, at),
            Outcome::NoCode => Self::decide_no_code(snap, why, job),
            Outcome::NoChange => Self::decide_no_change(snap, why, job, now),
            Outcome::NotMine => Self::decide_not_mine(snap, why, job),
        }
    }

    fn decide_fixed(
        snap: &SettleItemSnap,
        why: &str,
        job: &str,
        at: Option<&str>,
    ) -> Result<(Decision<SettleAction>, String), Failure> {
        if !Self::is_answerable(snap.state) && snap.state != Some(Item::FixedLocally) {
            return Err(refused(format!(
                "{} is {}: nothing to fix",
                snap.id, snap.word
            )));
        }
        let mut decision = Decision::default();
        Self::push_item_with_rider(
            &mut decision.changes,
            &mut decision.actions,
            snap,
            ItemEvent::Fixed,
            job,
            Some(at.unwrap_or_default()),
        );
        decision.changes.push(Change::NoteText {
            kind: SAID,
            key: format!("{}/{}", snap.key, snap.id),
            value: Self::said_note(Outcome::Fixed, why),
        });
        Ok((decision, format!("{} fixed locally", snap.id)))
    }

    fn decide_no_code(
        snap: &SettleItemSnap,
        why: &str,
        job: &str,
    ) -> Result<(Decision<SettleAction>, String), Failure> {
        if !Self::is_answerable(snap.state) {
            return Err(refused(format!(
                "{} is {}: nothing to fix",
                snap.id, snap.word
            )));
        }
        let mut decision = Decision::default();
        if snap.kind != "change" {
            if !snap.about_description {
                return Err(refused(format!(
                    "{} is about the code: stage the fix and say fixed, or say no-change with the why (its fix already in the pushed head: `ticket-workflow settled <id> fixed` with nothing staged)",
                    snap.id
                )));
            }
            if !snap.edited_kept {
                return Err(refused(
                    "the description is not edited yet: run `ticket-workflow pr-edit <repo#number> --body-file <file>` (or `--title`), then ticket-workflow settled <id> no-code",
                ));
            }
            decision.actions.push(SettleAction::EditUsed);
        }
        Self::push_item_with_rider(
            &mut decision.changes,
            &mut decision.actions,
            snap,
            ItemEvent::Edited,
            job,
            None,
        );
        decision.changes.push(Change::NoteText {
            kind: SAID,
            key: format!("{}/{}", snap.key, snap.id),
            value: Self::said_note(Outcome::NoCode, why),
        });
        Ok((decision, format!("{} done", snap.id)))
    }

    fn decide_not_mine(
        snap: &SettleItemSnap,
        why: &str,
        job: &str,
    ) -> Result<(Decision<SettleAction>, String), Failure> {
        if !Self::is_closable(snap.state) {
            return Err(refused(format!(
                "{} is {}: it cannot be not mine",
                snap.id, snap.word
            )));
        }
        Ok((
            Decision {
                changes: vec![
                    Change::MoveSession(
                        Move {
                            tbl: ITEM,
                            key: format!("{}/{}", snap.key, snap.id),
                            event: ItemEvent::NotRelevant.word(),
                            by: Who::ANY_SESSION,
                            why: String::new(),
                            job_kind: None,
                            read: snap.version,
                        },
                        job.into(),
                    ),
                    Change::NoteText {
                        kind: SAID,
                        key: format!("{}/{}", snap.key, snap.id),
                        value: Self::said_note(Outcome::NotMine, why),
                    },
                ],
                actions: Vec::new(),
            },
            format!("{} not mine", snap.id),
        ))
    }

    fn push_item_with_rider(
        changes: &mut Vec<Change>,
        actions: &mut Vec<SettleAction>,
        snap: &SettleItemSnap,
        event: ItemEvent,
        job: &str,
        fixed_at: Option<&str>,
    ) {
        Self::push_close_moves(changes, snap, event, job, fixed_at);
        if let Some(rider) = &snap.rider {
            if Self::is_answerable(rider.state) {
                let rs = Self::rider_snap(snap, rider);
                Self::push_close_moves(changes, &rs, event, job, fixed_at);
                actions.push(SettleAction::ClosedRider(rider.id.clone()));
            }
        }
    }

    fn decide_no_change(
        snap: &SettleItemSnap,
        why: &str,
        job: &str,
        now: i64,
    ) -> Result<(Decision<SettleAction>, String), Failure> {
        let mut decision = Decision::default();
        if snap.kind == "check" {
            decision.changes.push(Change::NoteText {
                kind: SAID,
                key: format!("{}/{}", snap.key, snap.id),
                value: why.into(),
            });
            decision.changes.push(Change::NoteText {
                kind: SAID_AT,
                key: format!("{}/{}", snap.key, snap.id),
                value: clock::stamp(now),
            });
            return Ok((decision, format!("{} word kept on the card", snap.id)));
        }
        if snap.kind == "change" {
            if !Self::is_closable(snap.state) {
                return Err(refused(format!(
                    "{} is {}: it cannot be left as is",
                    snap.id, snap.word
                )));
            }
            decision.changes.push(Change::MoveSession(
                Move {
                    tbl: ITEM,
                    key: format!("{}/{}", snap.key, snap.id),
                    event: ItemEvent::Leave.word(),
                    by: Who::ANY_SESSION,
                    why: String::new(),
                    job_kind: None,
                    read: snap.version,
                },
                job.into(),
            ));
            decision.changes.push(Change::NoteText {
                kind: SAID,
                key: format!("{}/{}", snap.key, snap.id),
                value: Self::said_note(Outcome::NoChange, why),
            });
            return Ok((decision, format!("{} left as is", snap.id)));
        }
        match snap.state {
            Some(Item::Open | Item::Asked | Item::Debating) => {}
            Some(Item::YourCall) => {
                let reason = if snap.said.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", snap.said)
                };
                return Err(refused(format!(
                    "{} went to you{reason}: answer it no more, you pick on the card",
                    snap.id
                )));
            }
            Some(Item::Agreed) => {
                return Err(refused(format!(
                    "{} is Agreed: nothing to dispute (its fix already in the pushed head: `ticket-workflow settled <id> fixed` with nothing staged)",
                    snap.id
                )));
            }
            Some(
                Item::FixedLocally
                | Item::Staged
                | Item::Pushed
                | Item::Done
                | Item::NotRelevant
                | Item::LeftAsIs,
            )
            | None => {
                return Err(refused(format!(
                    "{} is {}: nothing to dispute",
                    snap.id, snap.word
                )));
            }
        }
        if let Some(call_why) = &snap.debate_to_you {
            return Ok((decision, format!("{} goes to you ({call_why})", snap.id)));
        }
        decision.changes.push(Change::NoteText {
            kind: SAID,
            key: format!("{}/{}", snap.key, snap.id),
            value: Self::said_note(Outcome::NoChange, why),
        });
        Ok((
            decision,
            format!("{} answered, the review reads it", snap.id),
        ))
    }

    fn push_close_moves(
        changes: &mut Vec<Change>,
        snap: &SettleItemSnap,
        event: ItemEvent,
        job: &str,
        fixed_at: Option<&str>,
    ) {
        let item_key = format!("{}/{}", snap.key, snap.id);
        let mut read = snap.version;
        if Self::is_closable(snap.state) {
            changes.push(Change::MoveSession(
                Move {
                    tbl: ITEM,
                    key: item_key.clone(),
                    event: ItemEvent::Agree.word(),
                    by: Who::ANY_SESSION,
                    why: String::new(),
                    job_kind: None,
                    read,
                },
                job.into(),
            ));
            read += 1;
        }
        if event != ItemEvent::Fixed || snap.state != Some(Item::FixedLocally) {
            changes.push(Change::MoveSession(
                Move {
                    tbl: ITEM,
                    key: item_key.clone(),
                    event: event.word(),
                    by: Who::ANY_SESSION,
                    why: String::new(),
                    job_kind: None,
                    read,
                },
                job.into(),
            ));
        }
        if let Some(place) = fixed_at {
            changes.push(Change::NoteText {
                kind: FIXED_AT,
                key: item_key,
                value: place.into(),
            });
        }
    }

    fn rider_snap(parent: &SettleItemSnap, rider: &RiderSnap) -> SettleItemSnap {
        SettleItemSnap {
            key: parent.key.clone(),
            id: rider.id.clone(),
            kind: "finding".into(),
            state: rider.state,
            word: String::new(),
            version: rider.version,
            about_description: false,
            edited_kept: false,
            debate_to_you: None,
            said: String::new(),
            rider: None,
        }
    }
}

#[cfg(test)]
#[path = "tests/settled.rs"]
mod tests;
