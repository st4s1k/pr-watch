use prw_answers::foldopens::{HoldCheck, HoldCondition, HoldPr, WaitLink, WaitMark, WaitOpens};
use prw_types::clock;

use crate::holdconditions::{HoldConditionState, HoldPrState};
use crate::merge_notes::WaitMarkState;
use crate::mineentry::said_str;
use crate::owncard::OwnCard;

const STALE: i64 = 600;

pub(crate) struct WaitBody;

impl WaitBody {
    pub(crate) fn build(pr: &OwnCard, key: &str, now: i64) -> WaitOpens {
        let wait = &pr.wait;
        WaitOpens {
            key: key.to_string(),
            after: None,
            mark: wait.mark.as_ref().map(|mark| Self::line(mark, now)),
        }
    }

    fn line(mark: &WaitMarkState, now: i64) -> WaitMark {
        let link = (!mark.link.is_empty()).then(|| WaitLink {
            url: mark.link.clone(),
            name: "link".to_string(),
        });
        WaitMark {
            yours: mark.yours,
            ticket: mark.ticket.clone(),
            who: mark.who.clone(),
            what: mark.what.clone(),
            link,
            by: format!("{}{}", Self::holds(mark), Self::set_by(mark, now)),
            conditions: mark
                .conditions
                .iter()
                .map(|one| Self::condition(one, now))
                .collect(),
        }
    }

    fn condition(one: &HoldConditionState, now: i64) -> HoldCondition {
        let marked = (!one.by.is_empty()).then(|| {
            let at = said_str((!one.at.is_empty()).then_some(one.at.as_str()), now);
            let at = if at.is_empty() { at } else { format!(", {at}") };
            format!("marked by {}{at}", one.by)
        });
        let check = one.check.as_ref().map(|check| HoldCheck {
            kind: Some(check.kind.as_str().to_string()),
            text: check.text.clone(),
        });
        HoldCondition {
            status: one.status.as_str().to_string(),
            text: one.text.clone(),
            check,
            pr: one.pr.as_ref().map(|pr| Self::seen(pr, now)),
            gone: one.gone,
            names: one.names.iter().map(|pr| Self::seen(pr, now)).collect(),
            marked,
        }
    }

    fn seen(row: &HoldPrState, now: i64) -> HoldPr {
        let at = row.read_at.as_deref().and_then(clock::parse);
        let seen = match at.filter(|at| now - at > STALE) {
            Some(at) => format!("seen {} ago", clock::span(now - at)),
            None => String::new(),
        };
        HoldPr {
            key: row.key.clone(),
            state: row.state.clone(),
            seen,
            url: row.url.clone(),
            mine: row.mine,
        }
    }

    fn holds(mark: &WaitMarkState) -> String {
        match mark.pr.as_deref().filter(|pr| !pr.is_empty()) {
            Some(pr) => format!("{} and the PRs on it", pr.replacen('#', " #", 1)),
            None => mark.ticket.clone(),
        }
    }

    fn set_by(mark: &WaitMarkState, now: i64) -> String {
        if mark.by.is_empty() {
            return String::new();
        }
        let at = if mark.at.is_empty() {
            String::new()
        } else {
            format!(", {}", said_str(Some(mark.at.as_str()), now))
        };
        format!(" · set by {}{at}", mark.by)
    }
}

#[cfg(test)]
#[path = "tests/minewait.rs"]
mod tests;
