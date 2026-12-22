use prw_core::errorreport::{ErrorNote, ErrorReporter, ErrorSeverity};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::error::Fault;
use crate::week::WeekCount;
use crate::weekstats::Refusal;
use crate::Error;

pub(crate) const SOURCE: &str = "background sessions";
pub(crate) const SINGLE_STEPS: &str = "A * session: a step was refused: *";

pub(crate) struct Refused<'a> {
    pub(crate) kind: &'a str,
    pub(crate) call: &'a Value,
    pub(crate) line: &'a Error,
    pub(crate) state_dir: Option<&'a StateDir>,
}

impl Refused<'_> {
    fn step(&self) -> &str {
        self.call["tool_input"]["command"]
            .as_str()
            .or_else(|| self.call["toolCall"]["args"]["CommandLine"].as_str())
            .or_else(|| self.call["tool_name"].as_str())
            .or_else(|| self.call["toolCall"]["name"].as_str())
            .unwrap_or("a tool")
    }

    pub(crate) fn broke(
        state_dir: Option<&StateDir>,
        errors: &dyn ErrorReporter,
        kind: Option<&str>,
        what: &str,
    ) {
        let Some(state_dir) = state_dir else {
            return;
        };
        errors.report(
            state_dir,
            ErrorNote {
                source: SOURCE.into(),
                severity: ErrorSeverity::Warning,
                message: format!("PR Watch's guard broke: {what}"),
                detail: kind.map(|name| format!("kind: {name}")),
                use_caller: true,
                quiet: false,
                key: None,
                occurrence: None,
            },
        );
    }

    pub(crate) fn told(&self, errors: &dyn ErrorReporter) {
        let Some(state_dir) = self.state_dir else {
            return;
        };
        let reason = match self.line.fault() {
            Fault::Refusal(reason) => reason,
            Fault::Broke => {
                Self::broke(
                    self.state_dir,
                    errors,
                    Some(self.kind),
                    &self.line.to_string(),
                );
                return;
            }
        };
        WeekCount::on(state_dir).record(
            errors,
            clock::now(),
            &Refusal {
                kind: self.kind,
                step: self.step(),
                answer: &self.line.to_string(),
                reason,
                missing: self.line.missing().as_deref(),
            },
        );
    }
}

#[cfg(test)]
#[path = "tests/refused.rs"]
mod tests;
