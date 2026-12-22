use std::path::Path;

use prw_core::cli::limithit::LimitHit;
use prw_core::cli::log::SessionLog;
use prw_core::cli::reset::Reset;
use prw_core::cli::Cli;
use prw_store::fable;

use crate::record::Record;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanStop {
    pub cli: Cli,
    pub said: String,
    pub reset: Reset,
}

impl PlanStop {
    pub fn by(cli: Cli, hit: LimitHit, seen: i64) -> Self {
        let reset = hit.reset_at(seen);
        Self {
            cli,
            said: hit.text,
            reset,
        }
    }

    pub fn of(record: &Record) -> Option<Self> {
        let conversation = record.conversation.as_ref()?;
        let log = SessionLog::of(record.cli, Path::new(&record.folder), conversation)?;
        Self::in_log(&log, record)
    }

    pub(crate) fn in_log(log: &SessionLog, record: &Record) -> Option<Self> {
        let hit = LimitHit::last_in(log)?;
        Some(Self::by(record.cli, hit, record.event_at))
    }

    pub fn runs(&self, now: i64) -> bool {
        now < self.reset.at()
    }

    pub fn is_fable_only(&self) -> bool {
        self.cli.claude_model_rules() && fable::is_fable(&self.said)
    }

    pub(crate) fn forgives(&self, told_at: i64) -> bool {
        matches!(self.reset, Reset::Named(at) if told_at < at)
    }
}
