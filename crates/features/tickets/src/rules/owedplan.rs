use crate::rules::auto::retry_waits;

pub const NOTE: &str = "owes-plan";
pub const NOT_TRIED: i64 = 0;

#[derive(Debug, PartialEq, Eq)]
pub enum OwedPlanNext {
    Drop,
    Wait,
    Begin,
}

pub struct OwedPlan {
    pub at_plan: bool,
    pub session_live: bool,
    pub yours: bool,
    pub failed_at: Option<i64>,
    pub now: i64,
}

impl OwedPlan {
    pub fn next(&self) -> OwedPlanNext {
        if !self.at_plan || self.session_live {
            OwedPlanNext::Drop
        } else if !self.yours || retry_waits(self.failed_at, self.now) {
            OwedPlanNext::Wait
        } else {
            OwedPlanNext::Begin
        }
    }
}

#[cfg(test)]
#[path = "tests/owedplan.rs"]
mod tests;
