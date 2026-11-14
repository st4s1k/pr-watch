//! How one write to GitHub ended, parsed once from what `gh` said.
use std::fmt;

use crate::gh::Failed;
use crate::reach::Reach;
use crate::GithubError;

/// Why a write did not land, on one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Why(pub String);

impl fmt::Display for Why {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// How one write ended, parsed once from what `gh` said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrote {
    /// It took the write, and here is its id (empty when GitHub gives none).
    Done(String),
    /// The target was as wanted already: nothing was written.
    Already,
    /// It may have landed (the call was killed or lost its answer): read before any retry.
    Unsure(Why),
    /// It never left this Mac: the next check tries again.
    Unreached(Why),
    /// GitHub's answer is no: the owner decides.
    Refused(Why),
}

impl Wrote {
    /// `Done` and `Already` are done: the id (empty for `Already`). Every other end is its words.
    pub fn landed(self) -> Result<String, GithubError> {
        match self {
            Wrote::Done(id) => Ok(id),
            Wrote::Already => Ok(String::new()),
            Wrote::Unsure(why) | Wrote::Unreached(why) | Wrote::Refused(why) => {
                Err(GithubError::from_line(why.0))
            }
        }
    }
}

/// What a failed call says in the words of one line.
pub(super) fn said(failed: &Failed) -> String {
    match failed {
        Failed::TimedOut => GithubError::GhTimedOut.to_string(),
        Failed::Said(why) => why.clone(),
    }
}

/// What a failed write is: killed or answer lost (`Unsure`), never left this Mac or turned away (`Unreached`), or an
/// answer (`Refused`).
pub(super) fn classify(failed: Failed) -> Wrote {
    let why = Why(said(&failed));
    match failed.reach() {
        Reach::Lost => Wrote::Unsure(why),
        Reach::Offline | Reach::Turned => Wrote::Unreached(why),
        Reach::Answered => Wrote::Refused(why),
    }
}

#[cfg(test)]
#[path = "tests/wrote.rs"]
mod tests;
