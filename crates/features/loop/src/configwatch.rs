use prw_core::configkept::{ConfigKept, ConfigReadError};
use prw_core::errorreport::ErrorSeverity;
use prw_errors::{Record, Report};
use prw_store::power::Power;
use prw_types::clock;
use prw_types::statedir::StateDir;

const SOURCE: &str = "config";
const ONE_RECORD: &str = "config|does not read";
const FIX_ACCESS: &str =
    "Give your user the right to read config.json. The last good settings are used until then.";
const FIX_TEXT: &str = "Open Settings and press Undo last save, or correct the file. The last good settings are used until then.";

pub(crate) struct Told {
    line: String,
    shut_down: bool,
    at: i64,
}

#[derive(Default)]
pub(crate) enum ConfigWatch {
    #[default]
    NotSeen,
    Reads,
    Broken(Told),
}

impl ConfigWatch {
    pub(crate) fn look(&mut self, state_dir: &StateDir) {
        match ConfigKept::read_if_there(state_dir) {
            Ok(Some(_)) => self.reads(state_dir),
            Ok(None) => {
                if matches!(self, Self::Broken(_)) {
                    self.reads(state_dir);
                }
            }
            Err(why) => self.broken(state_dir, &why),
        }
    }

    fn reads(&mut self, state_dir: &StateDir) {
        if !matches!(self, Self::Reads) {
            Record::recovered(state_dir, SOURCE);
            *self = Self::Reads;
        }
    }

    fn fix(why: &ConfigReadError) -> &'static str {
        match why {
            ConfigReadError::Io(_) => FIX_ACCESS,
            ConfigReadError::NotObject | ConfigReadError::Parse(_) => FIX_TEXT,
        }
    }

    fn broken(&mut self, state_dir: &StateDir, why: &ConfigReadError) {
        let line = why.to_string();
        let shut_down = Power::of(state_dir).is_off();
        if let Self::Broken(told) = self {
            let every = Report::still_failing_minutes(state_dir) * 60;
            let due = every > 0 && clock::now() - told.at >= every;
            if told.line == line && told.shut_down == shut_down && !due {
                return;
            }
        }
        let mut error = Report::new(SOURCE, ErrorSeverity::Critical.word(), &line);
        error.key = Some(ONE_RECORD.into());
        error.fix_hint = Some(Self::fix(why).into());
        error.recovers = true;
        if let Some((record, _)) = error.send(state_dir) {
            *self = Self::Broken(Told {
                line,
                shut_down,
                at: record.last_seen,
            });
        }
    }
}

#[cfg(test)]
#[path = "tests/configwatch.rs"]
mod tests;
