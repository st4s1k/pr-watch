use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_pr::engine::{PUSH_NOTE, STAGED_UNREAD};
use prw_pr::item::ItemEvent;
use prw_pr::items::ITEM;
use prw_pr::readat::ReadAt;
use prw_pr::treeread::READ_TREE;
use prw_store::decision::{Change, Decision, Move};
use prw_store::keep::{self, Say, SayEvent};
use prw_types::failure::{refused, Failure};
use prw_types::CommitSha;

const STAGERS: [(&str, &str); 3] = [
    ("fix", "fixes_staged"),
    ("build", "fixes_staged"),
    ("check", "fix_staged"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginRelation {
    SameHead,
    Rebased,
    Diverged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkFlags {
    pub git_staged: bool,
    pub reword_kept: bool,
}

pub struct LocalItemSnap {
    pub id: String,
    pub version: i64,
    pub is_finding: bool,
}

pub struct StageSnap {
    pub key: String,
    pub job: String,
    pub folder: String,
    pub note: Option<String>,
    pub note_say_version: i64,
    pub note_say_needs_write: bool,
    pub local_head: CommitSha,
    pub origin_branch: String,
    pub relation: OriginRelation,
    pub flags: WorkFlags,
    pub review_requested: bool,
    pub has_staged_finding: bool,
    pub local_items: Vec<LocalItemSnap>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StageAction {
    RunNoPush,
    DonePr { word: &'static str, job: String },
}

pub struct FixesRule;

impl FixesRule {
    pub fn ends_word(job: &str, conflict_held: bool) -> Option<&'static str> {
        if let Some((_, word)) = STAGERS
            .iter()
            .find(|(kind, _)| job.starts_with(&format!("{kind}-")))
        {
            return Some(word);
        }
        (job.starts_with("conflict-") && conflict_held).then_some("solved")
    }

    pub fn no_job_error(held: Option<String>, key: &str, state_word: &str) -> Failure {
        refused(held.unwrap_or_else(|| format!("no fix job runs on {key}: it is {state_word}")))
    }

    pub fn decide_stage(
        read: &ReadAt<StageSnap>,
        word: &'static str,
    ) -> Result<Decision<StageAction>, Failure> {
        let snap = &read.value;
        let has_work = snap.flags.git_staged || snap.flags.reword_kept;
        let rebased = snap.relation == OriginRelation::Rebased;
        if !has_work && !rebased {
            return Ok(Decision {
                changes: Vec::new(),
                actions: vec![StageAction::RunNoPush],
            });
        }
        if snap.relation == OriginRelation::Diverged {
            return Err(refused(format!(
                "your branch and origin have diverged: rebase onto origin/{} and stage again",
                snap.origin_branch
            )));
        }
        let mut decision = Decision::default();
        decision.changes.push(Change::PutStaged {
            key: snap.key.clone(),
            staged: keep::Staged {
                folder: snap.folder.clone(),
                head: Some(snap.local_head.clone()),
                read: Some(read.head.clone()),
            },
        });
        decision.changes.push(Change::Clear {
            kind: READ_TREE,
            key: snap.key.clone(),
        });
        if let Some(text) = snap.note.as_deref().filter(|text| !text.trim().is_empty()) {
            decision.changes.push(Change::NoteText {
                kind: PUSH_NOTE,
                key: snap.key.clone(),
                value: text.into(),
            });
            if snap.note_say_needs_write {
                decision.changes.push(Change::Move(Move {
                    tbl: Say::TABLE,
                    key: Say::note_key(&snap.key),
                    event: SayEvent::Write.word(),
                    by: Who::ANY_SESSION,
                    why: "its session wrote it".into(),
                    job_kind: None,
                    read: snap.note_say_version,
                }));
            }
        }
        let mut staged_finding_now = snap.has_staged_finding;
        for item in &snap.local_items {
            if item.is_finding {
                staged_finding_now = true;
            }
            decision.changes.push(Change::MoveSession(
                Move {
                    tbl: ITEM,
                    key: format!("{}/{}", snap.key, item.id),
                    event: ItemEvent::Stage.word(),
                    by: Who::ANY_SESSION,
                    why: snap.job.clone(),
                    job_kind: None,
                    read: item.version,
                },
                snap.job.clone(),
            ));
        }
        if snap.review_requested && staged_finding_now {
            decision.changes.push(Change::NoteText {
                kind: STAGED_UNREAD,
                key: snap.key.clone(),
                value: "1".into(),
            });
        } else {
            decision.changes.push(Change::Clear {
                kind: STAGED_UNREAD,
                key: snap.key.clone(),
            });
        }
        decision.actions.push(StageAction::DonePr {
            word,
            job: snap.job.clone(),
        });
        Ok(decision)
    }
}

#[cfg(test)]
#[path = "tests/fixes.rs"]
mod tests;
