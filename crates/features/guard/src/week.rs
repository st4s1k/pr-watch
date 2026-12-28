use std::sync::Mutex;

use prw_core::errorreport::{ErrorNote, ErrorReporter, ErrorSeverity};
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::refused::{SINGLE_STEPS, SOURCE};
use crate::weekstats::{Example, Refusal, WeekStats};

const WEEKS: &str = "Steps the guard refused, week of ";
static RECORD_LOCK: Mutex<()> = Mutex::new(());

pub(crate) struct WeekCount<'a> {
    state_dir: &'a StateDir,
}

impl<'a> WeekCount<'a> {
    pub(crate) fn on(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn record(&self, errors: &dyn ErrorReporter, now: i64, refusal: &Refusal) {
        let _guard = RECORD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let monday = clock::week_monday(now);
        let serve_key = format!("guard-week:{monday}");
        let example = Example::of(refusal);
        let key = format!("{SOURCE}|guard-week|{monday}");
        let old_weeks = format!("{WEEKS}*");
        errors.report_rollup(
            self.state_dir,
            &serve_key,
            &[&old_weeks, SINGLE_STEPS],
            &mut |existing| {
                let mut stats: WeekStats = existing
                    .and_then(|raw| serde_json::from_str(raw).ok())
                    .unwrap_or_default();
                stats.count(refusal, example.clone());
                let encoded = serde_json::to_string(&stats).unwrap_or_default();
                let note = ErrorNote {
                    source: SOURCE.into(),
                    severity: ErrorSeverity::Info,
                    message: format!("{WEEKS}{monday}"),
                    detail: Some(stats.detail()),
                    use_caller: false,
                    quiet: true,
                    key: Some(key.clone()),
                    occurrence: Some(example.text()),
                };
                (encoded, note)
            },
        );
    }
}

#[cfg(test)]
#[path = "tests/week.rs"]
mod tests;
