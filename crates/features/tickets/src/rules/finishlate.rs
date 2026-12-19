use prw_types::clock;

pub const LATE_KIND: &str = "finish late";
pub const LATE_STALE: i64 = clock::DAY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LateOutcome {
    Untold(&'static str),
    Overdue(&'static str),
    KeepWaiting,
}

pub struct FinishCheck;

impl FinishCheck {
    pub fn due(waited: i64, since: i64, limit: i64, reported: Option<i64>) -> bool {
        (limit..=limit + LATE_STALE).contains(&waited) && reported != Some(since)
    }

    pub fn decide(told: bool, overdue: bool) -> LateOutcome {
        if !told {
            LateOutcome::Untold("no session of PR Watch's is on it")
        } else if overdue {
            LateOutcome::Overdue("its session did not finish the delivery")
        } else {
            LateOutcome::KeepWaiting
        }
    }

    pub fn report_what(key: &str, number: &str) -> String {
        format!("{key}: its session did not finish the delivery after PR #{number} merged")
    }

    pub fn report_detail(key: &str, limit: i64) -> String {
        format!(
            "It did not say `step {key} done` within {} hours of the merge.",
            limit / 3600
        )
    }
}

#[cfg(test)]
#[path = "tests/finishlate.rs"]
mod tests;
