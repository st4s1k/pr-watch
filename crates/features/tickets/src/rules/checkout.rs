use std::fmt;

use prw_core::state::State;
use prw_types::clock;

use crate::step::Step;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptWork {
    Nothing,
    AtWork,
    Ended,
}

impl KeptWork {
    pub fn of_steps<'a>(states: impl IntoIterator<Item = &'a str>) -> Self {
        states
            .into_iter()
            .filter(|state| !state.is_empty())
            .fold(Self::Nothing, |found, state| {
                let ended = Step::parse(state).is_some_and(Step::work_ended);
                if ended && found != Self::AtWork {
                    Self::Ended
                } else {
                    Self::AtWork
                }
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptPrs {
    Nothing,
    Open,
    Ended,
}

impl KeptPrs {
    pub fn of_open(open: impl IntoIterator<Item = bool>) -> Self {
        open.into_iter().fold(Self::Nothing, |found, open| {
            if open || found == Self::Open {
                Self::Open
            } else {
                Self::Ended
            }
        })
    }
}

pub struct CheckoutFacts {
    pub in_use: bool,
    pub work: KeptWork,
    pub prs: KeptPrs,
    pub age: i64,
    pub keep_days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    PrsEnded,
    NothingKept { days: u32 },
}

impl fmt::Display for Goes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PrsEnded => f.write_str("its PRs ended"),
            Self::NothingKept { days } => write!(
                f,
                "nothing is kept of the ticket and the folder is older than {days} days"
            ),
        }
    }
}

impl CheckoutFacts {
    pub fn goes_when_clean(&self) -> Option<Goes> {
        if self.in_use || self.prs == KeptPrs::Open {
            return None;
        }
        let days = self.keep_days;
        match self.work {
            KeptWork::AtWork => None,
            KeptWork::Ended => (self.prs == KeptPrs::Ended).then_some(Goes::PrsEnded),
            KeptWork::Nothing => {
                (self.age > i64::from(days) * clock::DAY).then_some(Goes::NothingKept { days })
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/checkout.rs"]
mod tests;
