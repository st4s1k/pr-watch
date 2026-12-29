use prw_core::githost::Wrote;
use prw_core::table::TableDef;
use prw_core::HostError;
use prw_pr::engine::{MAIN_RED, RERUN};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::presses::{self, RerunRefusal};
use prw_pr::readat::ReadAt;
use prw_pr::rerun::{Rerun, RERUNS};
use prw_store::decision::{Change, Decision};
use prw_store::prjob::PrWork;
use prw_types::clock;

pub struct RerunOutcome {
    pub run_id: String,
    pub ok: bool,
    pub missed: bool,
    pub why: String,
}

pub struct RerunSnap {
    pub key: String,
    pub picture: Picture,
}

pub struct RerunPlanSnap {
    pub key: String,
    pub toast: String,
    pub check: String,
    pub run: String,
    pub head: String,
}

pub struct SessionStartSnap {
    pub key: String,
    pub pr_state: Pr,
    pub hands_over: bool,
    pub claim: Option<String>,
    pub held_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckSessionAction {
    Log(String),
    HandOver(PrWork),
    StartLocal,
}

pub struct ChecksRule;

impl ChecksRule {
    pub fn red(picture: &Picture) -> bool {
        picture.mine
            && !picture.your_draft()
            && !picture.merged
            && !picture.closed
            && picture.checks.failing > 0
    }

    pub fn decide_main(name: &str, blocked: Option<bool>) -> Decision<()> {
        let mut changes = Vec::new();
        match blocked {
            Some(true) => changes.push(Change::NoteText {
                kind: MAIN_RED,
                key: name.into(),
                value: "1".into(),
            }),
            Some(false) => changes.push(Change::Clear {
                kind: MAIN_RED,
                key: name.into(),
            }),
            None => {}
        }
        Decision {
            changes,
            actions: Vec::new(),
        }
    }

    pub fn classify_rerun(id: &str, wrote: &Wrote) -> RerunOutcome {
        match wrote {
            Wrote::Done(_) | Wrote::Already => RerunOutcome {
                run_id: id.into(),
                ok: true,
                missed: false,
                why: String::new(),
            },
            Wrote::Refused(why) => RerunOutcome {
                run_id: id.into(),
                ok: false,
                missed: false,
                why: why.to_string(),
            },
            Wrote::Unsure(why) | Wrote::Unreached(why) => RerunOutcome {
                run_id: id.into(),
                ok: false,
                missed: true,
                why: why.to_string(),
            },
        }
    }

    pub fn refused_list(why: &HostError) -> bool {
        match why {
            HostError::Gone(_) | HostError::Said(_) => true,
            HostError::NoProgram
            | HostError::LoginUnknown
            | HostError::TimedOut
            | HostError::Halted(_)
            | HostError::Unreached { .. }
            | HostError::NoNode(_)
            | HostError::NotModified(_)
            | HostError::Garbled { .. }
            | HostError::NotJson
            | HostError::Json { .. } => false,
        }
    }

    pub fn decide_rerun(
        read: &ReadAt<RerunSnap>,
        runs: &[String],
        outcomes: &[RerunOutcome],
        now: i64,
    ) -> Decision<()> {
        let snap = &read.value;
        if !Self::red(&snap.picture)
            || !snap.picture.check_flags.rerun_due
            || snap.picture.check_flags.main_red
        {
            return Decision::default();
        }
        let mut changes = Vec::new();
        let at = clock::stamp(now);
        let head = read.head_str().to_string();
        for row in &snap.picture.checks.rows {
            let Some(run_id) = row.run().filter(|run| runs.iter().any(|id| id == run)) else {
                continue;
            };
            let outcome = outcomes.iter().find(|one| one.run_id == run_id);
            if outcome.is_some_and(|one| one.missed) {
                continue;
            }
            let why = outcome.map_or_else(String::new, |one| one.why.clone());
            let tried = Rerun {
                at: at.clone(),
                by: "app".into(),
                head: head.clone(),
                ok: why.is_empty(),
                why,
            };
            if let Ok(value) = serde_json::to_value(tried) {
                changes.push(Change::Note {
                    kind: RERUNS,
                    key: format!("{} {}", snap.key, row.name),
                    value,
                });
            }
        }
        if !outcomes.iter().any(|one| one.missed) {
            changes.push(Change::NoteText {
                kind: RERUN,
                key: snap.key.clone(),
                value: head,
            });
        }
        Decision {
            changes,
            actions: Vec::new(),
        }
    }

    pub fn rerun_plan(
        picture: Option<&Picture>,
        key: &str,
        toast: &str,
        check: &str,
        has_repo: bool,
    ) -> Result<RerunPlanSnap, (bool, String)> {
        let Some(pic) = picture.filter(|p| p.mine && !p.merged && !p.closed) else {
            return Err((false, format!("{toast} is not one of your open PRs")));
        };
        let Some(row) = pic
            .checks
            .rows
            .iter()
            .chain(&pic.checks.optional)
            .find(|row| row.name == check)
        else {
            return Err((
                false,
                format!(
                    "{toast}: {} does not fail now",
                    if check.is_empty() {
                        "which check?"
                    } else {
                        check
                    }
                ),
            ));
        };
        let run = match presses::rerun(pic, row) {
            Ok(run) => run,
            Err(RerunRefusal::NotYours) => {
                return Err((false, format!("{toast} is not one of your open PRs")));
            }
            Err(RerunRefusal::NoRun) => {
                return Err((
                    false,
                    format!(
                        "{toast}: {check} is not a GitHub Actions run: re-run it where it runs"
                    ),
                ));
            }
        };
        if !has_repo {
            return Err((false, format!("{toast}: which repo?")));
        }
        Ok(RerunPlanSnap {
            key: key.into(),
            toast: toast.into(),
            check: check.into(),
            run: run.into(),
            head: pic.head_str().into(),
        })
    }

    pub fn decide_rerun_keep(
        plan: &RerunPlanSnap,
        outcome: Result<(), HostError>,
        now: i64,
    ) -> (Decision<()>, (bool, String)) {
        match outcome {
            Ok(()) => {
                let tried = Rerun {
                    at: clock::stamp(now),
                    by: "you".into(),
                    head: plan.head.clone(),
                    ok: true,
                    why: String::new(),
                };
                let changes = serde_json::to_value(tried)
                    .map(|value| {
                        vec![Change::Note {
                            kind: RERUNS,
                            key: format!("{} {}", plan.key, plan.check),
                            value,
                        }]
                    })
                    .unwrap_or_default();
                (
                    Decision {
                        changes,
                        actions: Vec::new(),
                    },
                    (
                        true,
                        format!("{}: {}'s failed jobs run again", plan.toast, plan.check),
                    ),
                )
            }
            Err(why) => (
                Decision::default(),
                (
                    false,
                    format!("{}: {} not re-run: {why}", plan.toast, plan.check),
                ),
            ),
        }
    }

    pub fn decide_session_start(snap: &SessionStartSnap) -> Decision<CheckSessionAction> {
        if snap.pr_state != Pr::CheckFailing {
            return Decision::default();
        }
        if !snap.hands_over {
            return Decision {
                changes: Vec::new(),
                actions: vec![CheckSessionAction::StartLocal],
            };
        }
        if let Some(claim) = &snap.claim {
            return Decision {
                changes: Vec::new(),
                actions: vec![CheckSessionAction::Log(format!("{}: {claim}", snap.key))],
            };
        }
        if let Some(session_id) = &snap.held_by {
            return Decision {
                changes: Vec::new(),
                actions: vec![CheckSessionAction::Log(format!(
                    "{}: {session_id} holds it already",
                    snap.key
                ))],
            };
        }
        Decision {
            changes: Vec::new(),
            actions: vec![CheckSessionAction::HandOver(PrWork::Check)],
        }
    }

    pub fn decide_try_again(
        key: &str,
        pr_state: Pr,
        version: i64,
        called: bool,
        table: &TableDef,
    ) -> Decision<()> {
        if !called || pr_state != Pr::YourCall {
            return Decision::default();
        }
        super::retry_move(
            key,
            pr_state,
            Pr::CheckFailing,
            PrEvent::CheckAgain,
            "Try the fix again",
            version,
            table,
        )
    }
}

#[cfg(test)]
#[path = "tests/checks.rs"]
mod tests;
