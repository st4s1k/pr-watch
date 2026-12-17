use super::cargo::{Checks, CRATES};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct SavedChecks {
    app: bool,
    guard: bool,
    devboard: bool,
    crates: Vec<String>,
}

impl SavedChecks {
    pub(super) fn from_checks(checks: &Checks) -> Self {
        Self {
            app: checks.app,
            guard: checks.guard,
            devboard: checks.devboard,
            crates: checks.crates.iter().map(|c| (*c).to_string()).collect(),
        }
    }

    pub(super) fn into_checks(self) -> Checks {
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
