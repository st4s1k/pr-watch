use prw_errors::{Record, Report};
use prw_types::statedir::StateDir;

const SOURCE: &str = "page-read";
const MESSAGE: &str = "The window could not read its page from the database";
const FIX_HINT: &str = "It is read again at the next change.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadHealth {
    Failing(String),
    Works,
}

impl ReadHealth {
    pub fn tell(&self, state_dir: &StateDir) {
        match self {
            ReadHealth::Failing(why) => {
                let mut report = Report::new(SOURCE, "error", MESSAGE);
                report.detail = Some(why.clone());
                report.fix_hint = Some(FIX_HINT.into());
                let _ = report.send(state_dir);
            }
            ReadHealth::Works => Record::recovered(state_dir, SOURCE),
        }
    }
}

#[cfg(test)]
#[path = "tests/readhealth.rs"]
mod tests;
