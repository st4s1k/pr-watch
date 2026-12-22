use std::sync::Arc;

use prw_answers::tickets::Tickets;
use prw_core::cli::reset::Reset;
use prw_core::jira::Fail;
use prw_pr::check::JiraStep;
use prw_sessions::handover::Continued;
use prw_sessions::planstop::PlanStop;
use prw_types::clock;
use serde_json::Value;

use crate::decision::Action;
use crate::read::{Read, EMPTY_SECONDS_TO_BELIEVE};

pub const SOURCE: &str = "tickets";
pub(crate) const JIRA_REFUSED_LOGIN: &str = "Jira refused your login";

pub struct FailedRead<'a> {
    pub kept: &'a Value,
    pub fail: &'a Fail,
    pub site: &'a str,
    pub now: i64,
    pub seconds: f64,
}

impl FailedRead<'_> {
    pub fn updated_kept(&self) -> Value {
        let mut data = self.kept.clone();
        data["failedAt"] = Value::String(clock::stamp(self.now));
        data["refused"] = Value::Bool(matches!(self.fail, Fail::Refused(_)));
        data["failedSite"] = Value::String(self.site.to_string());
        Read::mark_empty_row(&mut data, self.fail, self.now);
        data
    }

    fn hint(&self) -> String {
        if Read::is_empty_answer(self.fail) {
            format!(
                "PR Watch keeps the last list. When Jira still answers so after {} minutes, \
                 My tickets shows no tickets.",
                EMPTY_SECONDS_TO_BELIEVE / 60
            )
        } else {
            "It is tried again at the next check.".into()
        }
    }

    fn summary(&self) -> &'static str {
        match self.fail {
            Fail::Network { .. } => Tickets::JIRA_DID_NOT_ANSWER,
            Fail::Refused(_) => JIRA_REFUSED_LOGIN,
            fail if Read::is_empty_answer(fail) => Tickets::JIRA_HAD_NO_TICKETS,
            Fail::Failed { .. } | Fail::NoSite(_) | Fail::NoLogin(_) | Fail::Unsupported(_) => {
                "The read of Jira failed"
            }
        }
    }

    pub fn report_action(&self) -> Option<Action> {
        (!self.fail.is_network()).then(|| Action::Report {
            source: SOURCE.into(),
            what: "My tickets' read of Jira failed".into(),
            detail: self.fail.to_string(),
            hint: Some(self.hint()),
        })
    }

    pub fn step(&self) -> JiraStep {
        JiraStep {
            state: "failed",
            summary: self.summary().into(),
            lines: vec![(self.fail.to_string(), true)],
            seconds: self.seconds,
        }
    }
}

pub struct LoginCheck;

impl LoginCheck {
    pub fn skip_reason(fail: &Fail) -> Option<&'static str> {
        match fail {
            Fail::NoSite(_) => Some("not set up"),
            Fail::NoLogin(_) => Some("no Jira login: paste a token in Settings › Accounts"),
            Fail::Network { .. }
            | Fail::Refused(_)
            | Fail::Failed { .. }
            | Fail::Unsupported(_) => None,
        }
    }
}

pub struct TicketAge;

impl TicketAge {
    pub fn is_young(at: Option<i64>, failed_at_is_null: bool, now: i64) -> bool {
        at.is_some_and(|at| now - at < 60) && failed_at_is_null
    }
}

pub enum ApplyOutcome<'a> {
    KeepAndClose(&'a Arc<Value>),
    Failed(&'a Fail),
}

pub struct FetchApply;

impl FetchApply {
    pub fn decide(result: &Result<Arc<Value>, Fail>) -> ApplyOutcome<'_> {
        match result {
            Ok(data) => ApplyOutcome::KeepAndClose(data),
            Err(fail) => ApplyOutcome::Failed(fail),
        }
    }
}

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

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
