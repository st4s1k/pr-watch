use prw_pr::readat::ReadAt;
use prw_push::lease::Leased;
use prw_store::decision::{Change, Decision};
use prw_types::CommitSha;

use crate::guards::Skip;
use crate::rebase::Ran;
use crate::rules::start::StartRule;

pub const START_KEPT: &str = "rebase-start";

pub struct WaitsSnap {
    pub key: String,
    pub by_check_or_job: bool,
    pub last_due: bool,
    pub under_key: Option<String>,
    pub under_holds_branch: bool,
    pub under_state_word: String,
}

pub struct RebaseEndSnap {
    pub kind: String,
    pub git_head: Option<CommitSha>,
    pub resolved_upstream: Option<CommitSha>,
    pub start_onto: String,
    pub login_confirmed: bool,
    pub rebase_open: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndGateOutcome {
    AlreadyOnBase { head: CommitSha },
    StillOpen,
    BaseMoved,
    NotSignedIn,
    ReadyToPush,
}

pub struct LeaseOutcome {
    pub word: &'static str,
    pub said: &'static str,
    pub pushed_ok: bool,
}

pub struct RebaseRule;

impl RebaseRule {
    pub fn last_due(
        last_state: &str,
        last_head: &str,
        last_main: &str,
        pic_head: &str,
        pic_tip: Option<&CommitSha>,
    ) -> bool {
        !(last_state == "skipped"
            && pic_tip.is_some_and(|tip| last_head == pic_head && last_main == tip.as_str()))
    }

    pub fn waits_reason(snap: &WaitsSnap) -> Option<String> {
        if snap.by_check_or_job && !snap.last_due {
            return Some("not rebased, tried at this head and base".into());
        }
        let base = snap
            .under_key
            .as_ref()
            .filter(|_| snap.under_holds_branch)?;
        Some(format!(
            "{} is built on {base}, which is {} first",
            snap.key,
            snap.under_state_word.to_lowercase()
        ))
    }

    pub fn decide_end_gate(
        read: &ReadAt<RebaseEndSnap>,
        key: &str,
    ) -> (Decision<()>, EndGateOutcome) {
        let snap = &read.value;
        if snap.rebase_open != Some(false) {
            return (Decision::default(), EndGateOutcome::StillOpen);
        }
        if snap.kind == "rebase" {
            if let Some(head) = &snap.git_head {
                if head == &read.head {
                    return (
                        Self::clear_start(key),
                        EndGateOutcome::AlreadyOnBase { head: head.clone() },
                    );
                }
            }
        }
        if StartRule::base_moved(snap.resolved_upstream.as_ref(), &snap.start_onto) {
            return (Self::clear_start(key), EndGateOutcome::BaseMoved);
        }
        if !snap.login_confirmed {
            return (Decision::default(), EndGateOutcome::NotSignedIn);
        }
        (Decision::default(), EndGateOutcome::ReadyToPush)
    }

    pub fn pressed_message(ran: &Ran, nice: &str) -> Option<String> {
        Some(match ran {
            Ran::Done(_, "conflict") => return None,
            Ran::Done(_, "rebased") => format!("Rebased {nice}"),
            Ran::Done(_, "already on its base") => {
                format!("{nice} is already on its base, nothing to push")
            }
            Ran::Done(_, said) => {
                let again = "Press Rebase now again once its card says Behind main";
                let why = Self::nothing_pushed(said, "during the rebase", again);
                format!("{nice}: {why}")
            }
            Ran::Waits(why) => format!("{nice} waits: {why}"),
            Ran::Skipped(why) => format!("{nice}: not rebased: {why}"),
        })
    }

    pub(crate) fn nothing_pushed(said: &str, moved_when: &str, again: &str) -> String {
        match said {
            "base moved" => format!("nothing pushed, its base moved {moved_when}. {again}"),
            "no start head" => format!(
                "nothing pushed, the rebase could not find where the branch started. {again}"
            ),
            _ => "someone pushed meanwhile, nothing pushed".into(),
        }
    }

    pub fn clear_start(key: &str) -> Decision<()> {
        Decision {
            changes: vec![Change::Clear {
                kind: START_KEPT,
                key: key.into(),
            }],
            actions: Vec::new(),
        }
    }

    pub fn decide_lease_outcome(pushed: Leased, kind: &str) -> LeaseOutcome {
        match (pushed, kind) {
            (Leased::Pushed, "rebase") => LeaseOutcome {
                word: "rebased",
                said: "rebased",
                pushed_ok: true,
            },
            (Leased::Pushed, _) => LeaseOutcome {
                word: "solved",
                said: "solved",
                pushed_ok: true,
            },
            (Leased::Lost, "rebase") => LeaseOutcome {
                word: "lease_lost",
                said: "rebase lease lost",
                pushed_ok: false,
            },
            (Leased::Lost, _) => LeaseOutcome {
                word: "lease_lost",
                said: "conflict lease lost",
                pushed_ok: false,
            },
        }
    }

    pub fn check_tail(output: &str, command: &str, tail_lines: usize) -> Skip {
        let lines: Vec<&str> = output.trim().lines().collect();
        let tail = lines[lines.len().saturating_sub(tail_lines)..].join("\n");
        let mut skip = Skip::new("check", format!("the check failed ({command})"));
        skip.detail = tail;
        skip
    }

    pub fn foreign_authors(
        people: &[prw_core::githost::CommitAuthor],
        me: Option<&prw_types::GitLogin>,
    ) -> Vec<String> {
        let mine: Vec<&str> = people
            .iter()
            .filter(|one| {
                one.login
                    .as_ref()
                    .is_some_and(|login| me.is_some_and(|me| login.eq_ignore_ascii_case(me)))
                    && !one.email.is_empty()
            })
            .map(|one| one.email.as_str())
            .collect();
        let mut others: Vec<String> = people
            .iter()
            .filter(|one| match &one.login {
                None => {
                    !mine.is_empty() && !one.email.is_empty() && !mine.contains(&one.email.as_str())
                }
                Some(login) => me.is_none_or(|me| !login.eq_ignore_ascii_case(me)),
            })
            .map(|one| {
                one.login
                    .as_ref()
                    .map_or_else(|| one.email.clone(), ToString::to_string)
            })
            .collect();
        others.sort();
        others.dedup();
        others
    }
}

#[cfg(test)]
#[path = "tests/rebase.rs"]
mod tests;
