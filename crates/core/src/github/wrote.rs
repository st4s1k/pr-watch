//! How one write to GitHub ended, parsed once from what `gh` said.
use std::fmt;

use crate::gh::{says_network, Failed};
use crate::process::STOPPED;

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
    pub fn landed(self) -> Result<String, String> {
        match self {
            Wrote::Done(id) => Ok(id),
            Wrote::Already => Ok(String::new()),
            Wrote::Unsure(why) | Wrote::Unreached(why) | Wrote::Refused(why) => Err(why.0),
        }
    }
}

/// What a failed call says in the words of one line.
pub(super) fn said(failed: &Failed) -> String {
    match failed {
        Failed::TimedOut => "gh did not answer in time".into(),
        Failed::Said(why) => why.clone(),
    }
}

/// The words of a call that may have reached GitHub before its answer was lost.
const MAY_HAVE_LANDED: [&str; 3] = ["timed out", "i/o timeout", "connection reset"];

/// What a failed write is: killed or answer lost (`Unsure`), never left this Mac (`Unreached`), or an answer (`Refused`).
pub(super) fn classify(failed: Failed) -> Wrote {
    let why = Why(said(&failed));
    let low = why.0.to_lowercase();
    match failed {
        Failed::TimedOut => Wrote::Unsure(why),
        Failed::Said(_) if low.contains(STOPPED) => Wrote::Unsure(why),
        Failed::Said(_) if MAY_HAVE_LANDED.iter().any(|words| low.contains(words)) => {
            Wrote::Unsure(why)
        }
        Failed::Said(_) if low.contains("cannot run") || says_network(&low) => {
            Wrote::Unreached(why)
        }
        Failed::Said(_) => Wrote::Refused(why),
    }
}

#[cfg(test)]
mod tests {
    use super::{classify, Wrote};
    use crate::gh::Failed;
    use crate::process::STOPPED;

    fn said(words: &str) -> Wrote {
        classify(Failed::Said(words.into()))
    }

    #[test]
    fn a_killed_call_may_have_landed() {
        assert!(matches!(classify(Failed::TimedOut), Wrote::Unsure(_)));
        assert!(matches!(said(&format!("gh {STOPPED}")), Wrote::Unsure(_)));
        assert!(matches!(said("read tcp: i/o timeout"), Wrote::Unsure(_)));
    }

    #[test]
    fn a_call_that_never_left_this_mac_is_unreached() {
        assert!(matches!(
            said("gh cannot run: no such file"),
            Wrote::Unreached(_)
        ));
        assert!(matches!(
            said("dial tcp: no such host"),
            Wrote::Unreached(_)
        ));
    }

    #[test]
    fn githubs_no_is_a_refusal() {
        assert!(matches!(
            said("HTTP 422: Validation Failed"),
            Wrote::Refused(_)
        ));
    }

    #[test]
    fn only_done_and_already_are_landed() {
        assert_eq!(Wrote::Done("7".into()).landed(), Ok("7".into()));
        assert_eq!(Wrote::Already.landed(), Ok(String::new()));
        assert_eq!(said("HTTP 422").landed(), Err("HTTP 422".into()));
    }
}
