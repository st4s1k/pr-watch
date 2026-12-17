use prw_core::errorreport::{ErrorNote, ErrorReporter, ErrorSeverity};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::Error;

const SOURCE: &str = "background sessions";
const STEP_MAX: usize = 200;
const WENT_ON: &str = "The session went on without it, or found another way.";
const GAP_HINT: &str =
    "If it needs this step, the list of what this kind of session may run lacks it: Copy details \
    and send it to whoever keeps your pr-watch.";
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
    fn no_gap(&self) -> Option<&'static str> {
        match self.line {
            Error::KeptOff(_) | Error::DeniedOption(_) | Error::ChatOnly(_) => Some(KEPT_OFF_HINT),
            Error::NoGap(_) => Some(USE_INSTEAD_HINT),
            Error::Expands => Some(QUOTES_HINT),
            Error::WrongForm(_) => Some(WRONG_FORM_HINT),
            Error::Shell(_) => Some(SHELL_HINT),
            Error::Refused(_)
            | Error::Stdin(_)
            | Error::Call(_)
            | Error::Limits(_)
            | Error::NoKind { .. } => None,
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

    pub(crate) fn told(&self, errors: &dyn ErrorReporter) {
        let Some(state_dir) = self.state_dir else {
            return;
        };
        let line = self.line;
        let (severity, hint) = match self.no_gap() {
            Some(why) => (
                ErrorSeverity::Info,
                format!("{why} The session heard: {line}."),
            ),
            None => (ErrorSeverity::Warning, GAP_HINT.to_string()),
        };
        errors.report(
            state_dir,
            ErrorNote {
                source: SOURCE.into(),
                severity,
                message: format!(
                    "A {} session: a step was refused: {}",
                    self.kind,
                    self.step()
                ),
                detail: Some(line.to_string()),
                fix_hint: Some(format!("{WENT_ON} {hint}")),
                use_caller: true,
            },
        );
    }
}

#[cfg(test)]
#[path = "tests/refused.rs"]
mod tests;
