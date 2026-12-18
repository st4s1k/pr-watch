use prw_core::errorreport::{ErrorNote, ErrorReporter, ErrorSeverity};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::error::{Fault, Reason};
use crate::week::WeekCount;
use crate::Error;

const SOURCE: &str = "background sessions";
const STEP_MAX: usize = 200;
const WENT_ON: &str = "The session went on without it, or found another way.";
const UNPROVED_HINT: &str =
    "The guard could not prove this step; the week's count shows how often.";
const KEPT_OFF_HINT: &str = "This step is kept off on purpose, so nothing is to add.";
const QUOTES_HINT: &str =
    "This step is allowed, only its quotes were refused, so nothing is to add.";
const SHELL_HINT: &str =
    "This step was refused for its shell form, the session's own, so nothing is to add.";
const WRONG_FORM_HINT: &str =
    "This prw word does not take that form, the session's own mistake, so nothing is to add.";
const USE_INSTEAD_HINT: &str = "This step has a prw command to use instead, so nothing is to add.";

pub(crate) struct Refused<'a> {
    pub(crate) kind: &'a str,
    pub(crate) call: &'a Value,
    pub(crate) line: &'a Error,
    pub(crate) state_dir: Option<&'a StateDir>,
}

impl Refused<'_> {
    fn hint_for(reason: Reason) -> &'static str {
        match reason {
            Reason::KeptOff => KEPT_OFF_HINT,
            Reason::UseInstead => USE_INSTEAD_HINT,
            Reason::Quotes => QUOTES_HINT,
            Reason::WrongForm => WRONG_FORM_HINT,
            Reason::Shell => SHELL_HINT,
            Reason::Unproved | Reason::UnknownProgram | Reason::UnknownOption => UNPROVED_HINT,
        }
    }

    fn step(&self) -> String {
        let command = self.call["tool_input"]["command"]
            .as_str()
            .or_else(|| self.call["toolCall"]["args"]["CommandLine"].as_str());
        let said = command
            .or(self.call["tool_name"].as_str())
            .or(self.call["toolCall"]["name"].as_str())
            .unwrap_or("a tool");
        said.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(STEP_MAX)
            .collect()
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
                fix_hint: None,
                use_caller: true,
                quiet: false,
                key: None,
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
        let line = self.line;
        let why = Self::hint_for(reason);
        let hint = format!("{why} The session heard: {line}.");
        errors.report(
            state_dir,
            ErrorNote {
                source: SOURCE.into(),
                severity: ErrorSeverity::Info,
                message: format!(
                    "A {} session: a step was refused: {}",
                    self.kind,
                    self.step()
                ),
                detail: Some(line.to_string()),
                fix_hint: Some(format!("{WENT_ON} {hint}")),
                use_caller: true,
                quiet: false,
                key: None,
            },
        );
        WeekCount::on(state_dir).record(errors, clock::now(), reason, line.missing().as_deref());
    }
}

#[cfg(test)]
#[path = "tests/refused.rs"]
mod tests;
