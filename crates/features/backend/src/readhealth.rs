use prw_core::log;
use prw_errors::{Record, Report};
use prw_types::statedir::StateDir;

const SOURCE: &str = "page-read";
const MESSAGE: &str = "The window could not read its page from the database";
const FIX_HINT: &str = "It is read again at the next change.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadHealth {
    Failing(String),
    StillFailing(String),
    Works,
}

impl ReadHealth {
    pub fn tell(&self, state_dir: &StateDir) -> bool {
        match self {
            ReadHealth::Failing(why) => {
                let kept = Self::keep(why, state_dir);
                let lost = if kept {
                    ""
                } else {
                    "; it could not be put in Errors either"
                };
                log::action(&format!(
                    "page reader: the page could not be read: {why}{lost}"
                ));
                kept
            }
            ReadHealth::StillFailing(why) => Self::keep(why, state_dir),
            ReadHealth::Works => {
                Record::recovered(state_dir, SOURCE);
                true
            }
        }
    }

    fn keep(why: &str, state_dir: &StateDir) -> bool {
        let mut report = Report::new(SOURCE, "error", MESSAGE);
        report.detail = Some(why.into());
        report.fix_hint = Some(FIX_HINT.into());
        report.send(state_dir).is_some()
    }
}

#[cfg(test)]
#[path = "tests/readhealth.rs"]
mod tests;
