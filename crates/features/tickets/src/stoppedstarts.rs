use prw_errors::{Record, Report};
use prw_types::statedir::StateDir;

use crate::unread::Unread;

const SOURCE: &str = "tickets-by-itself";
const PLAN: &str = "Plan by itself";
const BUILD: &str = "Build by itself";

#[derive(Default)]
pub(crate) struct StoppedStarts {
    pub plan: Option<Unread>,
    pub build: Option<Unread>,
}

impl StoppedStarts {
    pub(crate) fn line(unread: &Unread) -> String {
        unread.line("none is started")
    }

    pub(crate) fn tell(&self, state_dir: &StateDir) {
        let (who, first) = match (&self.plan, &self.build) {
            (None, None) => return Record::recovered(state_dir, SOURCE),
            (Some(plan), None) => (PLAN.to_string(), plan),
            (None, Some(build)) => (BUILD.to_string(), build),
            (Some(plan), Some(_)) => (format!("{PLAN} and {BUILD}"), plan),
        };
        let mut lines: Vec<String> = [&self.plan, &self.build]
            .into_iter()
            .flatten()
            .map(Self::line)
            .collect();
        lines.dedup();
        let what = first.what();
        let mut error = Report::new(
            SOURCE,
            "warning",
            &format!("{who} cannot start a ticket: the {what} cannot be read"),
        );
        error.key = Some(SOURCE.into());
        error.detail = Some(lines.join("\n"));
        error.fix_hint = Some(first.fix());
        error.recovers = true;
        error.send(state_dir);
    }
}
