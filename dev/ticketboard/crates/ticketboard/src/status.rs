//! What one PR needs, worst first: its word, tone, next line and rank. Pure.
use crate::ci::{Ci, CiState};
use crate::facts::Review;
use crate::model::Tone;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrStatus {
    /// The required checks that failed.
    CiFailed(Vec<String>),
    ChangesAsked,
    Comments(u32),
    CiRunning,
    InReview,
    Approved,
    Merged,
}

impl PrStatus {
    pub fn of(state: &str, ci: Option<&Ci>, rv: &Review) -> PrStatus {
        if state == "MERGED" {
            return PrStatus::Merged;
        }
        if let Some(ci) = ci.filter(|ci| ci.state == CiState::Failed) {
            return PrStatus::CiFailed(ci.failed.clone());
        }
        if rv.changes > 0 {
            return PrStatus::ChangesAsked;
        }
        if rv.comments > 0 {
            return PrStatus::Comments(rv.comments);
        }
        if ci.is_some_and(|ci| ci.state == CiState::Running) {
            return PrStatus::CiRunning;
        }
        if rv.decision == "APPROVED" || (rv.decision.is_empty() && rv.approvals > 0) {
            return PrStatus::Approved;
        }
        PrStatus::InReview
    }

    pub fn word(&self) -> String {
        match self {
            PrStatus::CiFailed(_) => "CI failed".into(),
            PrStatus::ChangesAsked => "changes asked".into(),
            PrStatus::Comments(n) => format!("{n} comment{}", plural(*n)),
            PrStatus::CiRunning => "CI running".into(),
            PrStatus::InReview => "in review".into(),
            PrStatus::Approved => "approved".into(),
            PrStatus::Merged => "merged".into(),
        }
    }

    pub fn tone(&self) -> Tone {
        match self {
            PrStatus::CiFailed(_) | PrStatus::ChangesAsked | PrStatus::Comments(_) => Tone::Red,
            PrStatus::CiRunning => Tone::Blue,
            PrStatus::InReview => Tone::Amber,
            PrStatus::Approved | PrStatus::Merged => Tone::Green,
        }
    }

    /// What to do next on PR `number`; nothing once merged.
    pub fn todo(&self, number: u64) -> String {
        match self {
            PrStatus::CiFailed(names) if names.is_empty() => format!("Fix CI on PR #{number}"),
            PrStatus::CiFailed(names) => format!("Fix CI on PR #{number} ({})", names.join(", ")),
            PrStatus::ChangesAsked => format!("Make the changes asked for on PR #{number}"),
            PrStatus::Comments(n) => format!("Answer {n} comment{} on PR #{number}", plural(*n)),
            PrStatus::CiRunning => format!("Wait for CI on PR #{number}, then for its review"),
            PrStatus::InReview => format!("Get PR #{number} reviewed"),
            PrStatus::Approved => format!("Merge PR #{number}"),
            PrStatus::Merged => String::new(),
        }
    }

    /// 0 is the worst. An explicit match: a derived order would also compare the names and the count.
    pub fn rank(&self) -> u8 {
        match self {
            PrStatus::CiFailed(_) => 0,
            PrStatus::ChangesAsked => 1,
            PrStatus::Comments(_) => 2,
            PrStatus::CiRunning => 3,
            PrStatus::InReview => 4,
            PrStatus::Approved => 5,
            PrStatus::Merged => 6,
        }
    }
}

fn plural(n: u32) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

#[cfg(test)]
#[path = "tests/status.rs"]
mod tests;
