use prw_core::githost::Wrote;
use prw_core::table::TableDef;
use prw_pr::event::PrEvent;
use prw_pr::pr::Pr;
use prw_pr::readat::ReadAt;
use prw_pr::refusal::{Refusal, REFUSED};
use prw_store::decision::{Change, Decision};
use prw_types::failure::{refused, Failure};
use prw_types::CommitSha;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeReadiness {
    Ready,
    Hold,
}

pub struct MergeSnap {
    pub key: String,
    pub repo_name: String,
    pub is_merging: bool,
    pub ready: MergeReadiness,
    pub login_confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeAction {
    MergeOnHost { head: CommitSha },
    LogHold(String),
}

pub struct MergeOutcomeSnap {
    pub key: String,
    pub job: String,
    pub is_merging: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeOutcomeAction {
    FoldNotesAndDone { job: String },
    DoneRefused { job: String },
}

pub struct MergeRule;

impl MergeRule {
    pub fn decide(
        read: &ReadAt<MergeSnap>,
        working_now: bool,
        over_repos: &[String],
    ) -> Decision<MergeAction> {
        let snap = &read.value;
        if !working_now || !snap.is_merging || over_repos.contains(&snap.repo_name) {
            return Decision::default();
        }
        if !snap.login_confirmed {
            return Decision::default();
        }
        if snap.ready == MergeReadiness::Hold {
            return Decision {
                changes: Vec::new(),
                actions: vec![MergeAction::LogHold(format!(
                    "{}: no longer ready, its merge waits",
                    snap.key
                ))],
            };
        }
        Decision {
            changes: Vec::new(),
            actions: vec![MergeAction::MergeOnHost {
                head: read.head.clone(),
            }],
        }
    }

    pub fn decide_outcome(
        read: &ReadAt<MergeOutcomeSnap>,
        wrote: &Wrote,
        prior_refusal: Option<&Refusal>,
    ) -> Result<Decision<MergeOutcomeAction>, Failure> {
        let snap = &read.value;
        if !snap.is_merging {
            return Ok(Decision::default());
        }
        match wrote {
            Wrote::Done(_) | Wrote::Already => Ok(Decision {
                changes: vec![Change::Clear {
                    kind: REFUSED,
                    key: snap.key.clone(),
                }],
                actions: vec![MergeOutcomeAction::FoldNotesAndDone {
                    job: snap.job.clone(),
                }],
            }),
            Wrote::Unsure(why) | Wrote::Unreached(why) => {
                Err(refused(format!("not merged, GitHub did not answer: {why}")))
            }
            Wrote::Refused(why) => {
                let before = prior_refusal.filter(|kept| kept.head == read.head_str());
                let next = Refusal {
                    why: why.to_string(),
                    head: read.head_str().to_string(),
                    tries: before.map_or(0, |kept| kept.tries) + 1,
                };
                let value = serde_json::to_value(&next).unwrap_or_default();
                Ok(Decision {
                    changes: vec![Change::Note {
                        kind: REFUSED,
                        key: snap.key.clone(),
                        value,
                    }],
                    actions: vec![MergeOutcomeAction::DoneRefused {
                        job: snap.job.clone(),
                    }],
                })
            }
        }
    }

    pub fn decide_again(key: &str, pr_state: Pr, version: i64, table: &TableDef) -> Decision<()> {
        if pr_state != Pr::MergeRefused {
            return Decision::default();
        }
        super::retry_move(
            key,
            pr_state,
            Pr::Merging,
            PrEvent::Retry,
            "Try the merge again",
            version,
            table,
        )
    }
}

#[cfg(test)]
#[path = "tests/merge.rs"]
mod tests;
