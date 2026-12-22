use prw_core::macwait::{Macwait, Mark, Wait};
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};
use std::path::Path;

use crate::record::Record;

#[derive(Default)]
pub struct WaitMarks(Vec<Mark>);

impl WaitMarks {
    pub fn live(state_dir: &StateDir) -> Self {
        Self(Macwait::new(state_dir).live())
    }

    pub fn holds(&self, session: &Record) -> bool {
        self.0.iter().any(|mark| Self::is_of(mark, session))
    }

    pub fn has_build_wait(&self) -> bool {
        self.0.iter().any(|mark| mark.wait != Wait::Mac)
    }

    pub fn build_words(&self, session: &Record, now: i64) -> Option<String> {
        let mut own = self.0.iter().filter(|mark| Self::is_of(mark, session));
        own.find_map(|mark| match &mark.wait {
            Wait::Mac => None,
            Wait::Build { of, .. } => Some(format!(
                "Waits for the build of {}, {}",
                of.as_deref().unwrap_or("another session"),
                clock::minute_span(uncounted::awake(mark.since, now))
            )),
        })
    }

    fn is_of(mark: &Mark, session: &Record) -> bool {
        match &mark.wait {
            Wait::Build {
                waiter: Some(waiter),
                ..
            } => session
                .host
                .as_ref()
                .is_some_and(|host| host.as_str() == waiter),
            Wait::Build { waiter: None, .. } => Self::in_folder(mark, session),
            Wait::Mac => {
                let key = session.key.to_string();
                Self::in_folder(mark, session)
                    || (!key.is_empty() && mark.key.as_deref() == Some(key.as_str()))
            }
        }
    }

    fn in_folder(mark: &Mark, session: &Record) -> bool {
        !session.folder.is_empty()
            && HostPath::is_under(Path::new(&mark.folder), Path::new(&session.folder))
    }
}

#[cfg(test)]
#[path = "tests/waitmarks.rs"]
mod tests;
