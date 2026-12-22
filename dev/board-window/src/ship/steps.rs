use super::cargo::{phases, Checks, Step};
use super::packages::Packages;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steps {
    All,
    Quick,
    Rest,
}

impl Steps {
    pub(super) fn of(self, [fmt, quick, slow]: [Vec<Step>; 3]) -> [Vec<Step>; 3] {
        match self {
            Steps::All => [fmt, quick, slow],
            Steps::Quick => [fmt, quick, vec![]],
            Steps::Rest => [vec![], vec![], slow],
        }
    }

    pub fn any(self, checks: &Checks) -> bool {
        let steps = self.of(phases(checks, &Packages::default(), false));
        steps.iter().any(|part| !part.is_empty())
    }

    pub fn name(self) -> &'static str {
        match self {
            Steps::Quick => "quick checks (fmt, clippy, guard tests)",
            Steps::All | Steps::Rest => "cargo tests",
        }
    }

    pub fn log(self) -> &'static str {
        match self {
            Steps::Quick => "quick",
            Steps::All | Steps::Rest => "cargo",
        }
    }
}
