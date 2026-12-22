use prw_core::githost::{Why, Wrote};
use prw_core::process::Failed;
use prw_core::reach::Reach;
use prw_core::HostError;

pub(super) struct WriteAnswer;

impl WriteAnswer {
    pub(super) fn said(failed: &Failed) -> String {
        match failed {
            Failed::TimedOut => HostError::TimedOut.to_string(),
            Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why) => why.clone(),
        }
    }

    pub(super) fn classify(failed: &Failed) -> Wrote {
        let why = Why(Self::said(failed));
        match failed.reach() {
            Reach::Lost => Wrote::Unsure(why),
            Reach::Turned if HostError::is_server_error(&why.0) => Wrote::Unsure(why),
            Reach::Offline | Reach::Turned => Wrote::Unreached(why),
            Reach::Answered => Wrote::Refused(why),
        }
    }
}

#[cfg(test)]
#[path = "tests/wrote.rs"]
mod tests;
