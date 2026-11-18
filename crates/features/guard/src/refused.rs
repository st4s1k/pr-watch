//! A step the guard refused a session is one record in Errors, so a gap in what a kind of session may run is seen where
//! the other failures are: one record per step, counted when it comes again, with no notification. A step the list
//! lacks is a warning; a step kept off on purpose (`keptoff`), an allowed step refused only for its quotes, a step
//! refused for its shell form (a pipe, a redirect, an open quote), or a prw word typed with a form it does not take,
//! is info, with nothing to add.
use prw_core::statedir::StateDir;
use prw_errors::Report;
use serde_json::Value;

use crate::Error;

const SOURCE: &str = "background sessions";
/// The step as the record names it, at most this many characters.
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

/// A refusal the hook told a session: the session's kind, its tool call and the line it heard.
pub(crate) struct Refused<'a> {
    pub(crate) kind: &'a str,
    pub(crate) call: &'a Value,
    pub(crate) line: &'a Error,
}

impl Refused<'_> {
    /// Why this refusal shows no gap in a list; None when the list may lack the step.
    fn no_gap(&self) -> Option<&'static str> {
        match self.line {
            Error::KeptOff(_) => Some(KEPT_OFF_HINT),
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

    /// The step of the tool call: a Bash command, else the tool's name.
    fn step(&self) -> String {
        let command = self.call["tool_input"]["command"].as_str();
        let said = command
            .or(self.call["tool_name"].as_str())
            .unwrap_or("a tool");
        said.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(STEP_MAX)
            .collect()
    }

    /// Records the refusal in Errors.
    pub(crate) fn told(&self) {
        let Ok(state_dir) = StateDir::find(None) else {
            return;
        };
        let line = self.line;
        let (severity, hint) = match self.no_gap() {
            Some(why) => ("info", format!("{why} The session heard: {line}.")),
            None => ("warning", GAP_HINT.to_string()),
        };
        let mut error = Report::new(
            SOURCE,
            severity,
            &format!(
                "A {} session: a step was refused: {}",
                self.kind,
                self.step()
            ),
        );
        error.detail = Some(line.to_string());
        error.fix_hint = Some(format!("{WENT_ON} {hint}"));
        error.reporter = prw_errors::Report::caller();
        error.send(&state_dir);
    }
}
