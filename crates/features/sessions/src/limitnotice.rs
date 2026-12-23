use prw_core::cli::reset::Reset;
use prw_types::clock;

use crate::handover::Continued;
use crate::planstop::PlanStop;

pub struct LimitNotice<'a> {
    pub key: &'a str,
    pub stop: &'a PlanStop,
    pub continued: &'a Continued,
}

impl LimitNotice<'_> {
    pub fn line(&self) -> Option<String> {
        let hit = format!("{}: {} hit its limit", self.key, self.stop.cli.name());
        let said = &self.stop.said;
        match (self.continued, self.stop.reset) {
            (Continued::As(next_id), _) => Some(format!("{hit} ({said}), continued as {next_id}")),
            (Continued::CouldNot { other, why }, _) => Some(format!(
                "{hit} ({said}), could not go on with {}: {why}",
                other.name()
            )),
            (Continued::NotPossible, _) if self.stop.is_fable_only() => None,
            (Continued::NotPossible, Reset::Named(at)) => {
                Some(format!("{hit}, goes on after {}", clock::utc_time(at)))
            }
            (Continued::NotPossible, Reset::Guessed(at)) => Some(format!(
                "{hit} ({said}), PR Watch tries again after {}",
                clock::utc_time(at)
            )),
        }
    }
}
