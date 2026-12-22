use crate::picture::{MainDiff, StaleMain};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MustUpdate {
    Conflicts,
    StaleMainRed,
}

impl MustUpdate {
    pub fn of(main_diff: &MainDiff, stale_main: Option<&StaleMain>) -> Option<Self> {
        if main_diff.conflicts {
            return Some(Self::Conflicts);
        }
        stale_main
            .is_some_and(StaleMain::red)
            .then_some(Self::StaleMainRed)
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Conflicts => "conflicts with main",
            Self::StaleMainRed => "has a red Stale main check",
        }
    }
}
