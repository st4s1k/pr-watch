use crate::schedule::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextCheck {
    Now { number: u64 },
    AfterPowerOn(Mode),
    AfterRestart(Mode),
}

impl NextCheck {
    pub fn when(self) -> &'static str {
        match self {
            NextCheck::Now { .. } => "now",
            NextCheck::AfterPowerOn(Mode::Every(_)) => "after Power on",
            NextCheck::AfterPowerOn(Mode::Manual) => "at your next Check now, after Power on",
            NextCheck::AfterRestart(Mode::Every(_)) => "once PR Watch has started again",
            NextCheck::AfterRestart(Mode::Manual) => {
                "at your next Check now, once PR Watch has started again"
            }
        }
    }
}
