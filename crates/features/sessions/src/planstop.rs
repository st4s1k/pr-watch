use std::path::Path;

use prw_core::cli::limithit::{LimitHit, LimitSource};
use prw_core::cli::log::SessionLog;
use prw_core::cli::reset::Reset;
use prw_core::cli::Cli;
use prw_core::session::Kind;
use prw_store::fable;

use crate::record::Record;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanStop {
    pub cli: Cli,
    pub pool: &'static str,
    pub said: String,
    pub reset: Reset,
}

impl PlanStop {
    pub fn by(cli: Cli, hit: LimitHit, seen: i64) -> Self {
        Self::by_model(cli, "", hit, seen)
    }

    pub fn by_model(cli: Cli, model: &str, hit: LimitHit, seen: i64) -> Self {
        let reset = hit.reset_at(seen);
        Self {
            cli,
            pool: cli.provider().usage_pool(model),
            said: hit.text,
            reset,
        }
    }

    pub fn of(record: &Record) -> Option<Self> {
        let conversation = record.conversation.as_ref()?;
        let log = SessionLog::of(record.cli, Path::new(&record.folder), conversation)?;
        Self::in_log(&log, record)
    }

    pub fn on_screen(record: &Record, lines: &[String], seen: i64) -> Option<Self> {
        let hit = record
            .cli
            .provider()
            .limit_hit(&LimitSource::Screen(lines))?;
        Some(Self::by_model(record.cli, &record.cli_model, hit, seen))
    }

    pub fn reaps_refusal(kind: Kind) -> bool {
        kind != Kind::Review
    }

    pub fn refusal_in_log(record: &Record) -> Option<String> {
        let conversation = record.conversation.as_ref()?;
        let log = SessionLog::of(record.cli, Path::new(&record.folder), conversation)?;
        LimitHit::refusal_in(&log)
    }

    pub fn refusal_on_screen(record: &Record, lines: &[String]) -> Option<String> {
        LimitHit::refusal_on_screen(record.cli, lines)
    }

    pub(crate) fn in_log(log: &SessionLog, record: &Record) -> Option<Self> {
        let hit = LimitHit::last_in(log)?;
        Some(Self::by_model(
            record.cli,
            &record.cli_model,
            hit,
            record.event_at,
        ))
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
