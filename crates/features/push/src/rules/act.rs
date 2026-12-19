use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_pr::engine::PUSH_NOTE;
use prw_store::decision::{Change, Decision, Move};
use prw_store::keep::{Say, SayEvent};

pub struct NoteClaimSnap {
    pub key: String,
    pub text: Option<String>,
    pub state: Option<Say>,
    pub version: i64,
}

pub struct WorktreeSnap {
    pub pr_open: Option<bool>,
    pub in_use: bool,
    pub running: bool,
}

pub struct ActRule;

impl ActRule {
    pub fn removable_worktree(snap: &WorktreeSnap) -> bool {
        snap.pr_open == Some(false) && !snap.in_use && !snap.running
    }

    pub fn decide_note_claim(snap: &NoteClaimSnap) -> Decision<()> {
        if snap.text.is_none()
            || matches!(snap.state, Some(Say::Sending | Say::Posted | Say::Dropped))
        {
            return Decision::default();
        }
        let note_key = Say::note_key(&snap.key);
        let mut decision = Decision::default();
        if snap.state == Some(Say::Written) {
            decision.changes.push(Change::Move(Move {
                tbl: Say::TABLE,
                key: note_key.clone(),
                event: SayEvent::Due.word(),
                by: Who::App,
                why: "its push landed".into(),
                job_kind: None,
                read: snap.version,
            }));
            decision.changes.push(Change::Move(Move {
                tbl: Say::TABLE,
                key: note_key,
                event: SayEvent::Claim.word(),
                by: Who::App,
                why: "one run posts it".into(),
                job_kind: None,
                read: snap.version + 1,
            }));
        } else if matches!(snap.state, Some(Say::Due | Say::Unsure)) {
            decision.changes.push(Change::Move(Move {
                tbl: Say::TABLE,
                key: note_key,
                event: SayEvent::Claim.word(),
                by: Who::App,
                why: "one run posts it".into(),
                job_kind: None,
                read: snap.version,
            }));
        }
        decision
    }

    pub fn decide_note_settle(
        key: &str,
        version: i64,
        event: SayEvent,
        why: &str,
        posted: bool,
        same_text: bool,
    ) -> Decision<bool> {
        let note_key = Say::note_key(key);
        let mut changes = vec![Change::Move(Move {
            tbl: Say::TABLE,
            key: note_key.clone(),
            event: event.word(),
            by: Who::App,
            why: why.into(),
            job_kind: None,
            read: version,
        })];
        let mut actions = Vec::new();
        if posted {
            if same_text {
                changes.push(Change::Clear {
                    kind: PUSH_NOTE,
                    key: key.into(),
                });
            } else {
                actions.push(true);
            }
        }
        Decision { changes, actions }
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
