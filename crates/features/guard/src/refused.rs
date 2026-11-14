//! A step the guard refused a session is one record in Errors, so a gap in what a kind of session may run is seen where
//! the other failures are: one record per step, counted when it comes again, with no notification. A step the list
//! lacks is a warning; a step kept off on purpose (`keptoff`), or an allowed step refused only for its quotes, is info,
//! with nothing to add.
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

/// Why a refusal with `line` shows no gap in a list; None when the list may lack the step.
fn no_gap(line: &Error) -> Option<&'static str> {
    match line {
        Error::KeptOff(_) => Some(KEPT_OFF_HINT),
        Error::Expands => Some(QUOTES_HINT),
        Error::Refused(_)
        | Error::Stdin(_)
        | Error::Call(_)
        | Error::Limits(_)
        | Error::NoKind { .. } => None,
    }
}

/// The step of a tool call: a Bash command, else the tool's name.
fn step(call: &Value) -> String {
    let command = call["tool_input"]["command"].as_str();
    let said = command.or(call["tool_name"].as_str()).unwrap_or("a tool");
    said.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(STEP_MAX)
        .collect()
}

/// `line` is what the guard told the session; `kind` the session's kind.
pub(crate) fn told(kind: &str, call: &Value, line: &Error) {
    let Ok(state_dir) = StateDir::find(None) else {
        return;
    };
    let (severity, hint) = match no_gap(line) {
        Some(why) => ("info", format!("{why} The session heard: {line}.")),
        None => ("warning", GAP_HINT.to_string()),
    };
    let mut error = Report::new(
        SOURCE,
        severity,
        &format!("A {kind} session: a step was refused: {}", step(call)),
    );
    error.detail = Some(line.to_string());
    error.fix_hint = Some(format!("{WENT_ON} {hint}"));
    error.reporter = prw_errors::caller();
    prw_errors::report(&state_dir, &error);
}
