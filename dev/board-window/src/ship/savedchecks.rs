use super::cargo::{Checks, CRATES};
use super::wrong::Failing;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct SavedChecks {
    app: bool,
    guard: bool,
    devboard: bool,
    crates: Vec<String>,
}

impl SavedChecks {
    pub(super) fn of(failing: &Failing) -> Option<Self> {
        match failing {
            Failing::Cargo(checks) => Some(Self::from_checks(checks)),
            Failing::Dev => None,
        }
    }

    pub(super) fn failing(saved: Option<Self>) -> Failing {
        saved.map_or(Failing::Dev, |checks| Failing::Cargo(checks.into_checks()))
    }

    fn from_checks(checks: &Checks) -> Self {
        Self {
            app: checks.app,
            guard: checks.guard,
            devboard: checks.devboard,
            crates: checks.crates.iter().map(|c| (*c).to_string()).collect(),
        }
    }

    fn into_checks(self) -> Checks {
        let crates = CRATES
            .into_iter()
            .filter(|dir| self.crates.iter().any(|saved| saved == dir))
            .collect();
        Checks {
            app: self.app,
            guard: self.guard,
            devboard: self.devboard,
            crates,
            touched: Box::default(),
        }
    }
}
