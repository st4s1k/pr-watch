use prw_core::errorreport::ErrorSeverity;
use prw_errors::{Record, Report};
use prw_pr::unreadinstructions::UnreadInstructions;
use prw_types::statedir::StateDir;

use crate::InstructionsError;

const SOURCE: &str = "instructions";
const MESSAGE: &str = "Your instructions cannot be read, so no session starts";
const FIX: &str = "Correct the file. PR Watch tries again at the next check.";

pub(crate) struct ListFault<'a> {
    pub(crate) state_dir: &'a StateDir,
}

impl ListFault<'_> {
    pub(crate) fn follow<T>(
        &self,
        made: Result<T, InstructionsError>,
    ) -> Result<T, InstructionsError> {
        if let Err(InstructionsError::UnreadAtStart(why)) = &made {
            self.report(why);
        } else {
            Record::recovered(self.state_dir, SOURCE);
        }
        made
    }

    fn report(&self, why: &UnreadInstructions) {
        let mut error = Report::new(SOURCE, ErrorSeverity::Error.word(), MESSAGE);
        error.detail = Some(format!("{}: {}", why.path.display(), why.why));
        error.fix_hint = Some(FIX.into());
        error.recovers = true;
        error.send(self.state_dir);
    }
}

#[cfg(test)]
#[path = "tests/listfault.rs"]
mod tests;
