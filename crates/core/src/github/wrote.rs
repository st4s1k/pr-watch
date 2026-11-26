use std::fmt;

use crate::gh::Failed;
use crate::reach::Reach;
use crate::GithubError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Why(pub String);

impl fmt::Display for Why {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrote {
    Done(String),
    Already,
    Unsure(Why),
    Unreached(Why),
    Refused(Why),
}

impl Wrote {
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

pub(super) fn said(failed: &Failed) -> String {
    match failed {
        Failed::TimedOut => GithubError::GhTimedOut.to_string(),
        Failed::Said(why) => why.clone(),
    }
}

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
