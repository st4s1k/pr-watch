use prw_pr::readat::ReadAt;
use prw_sessions::options::Pass;

use crate::holds::{Hold, Reason};
use crate::queue::Entry;
use crate::reviewrules::Rules;
use crate::time::Day;

#[derive(Clone, Copy)]
pub enum Seen {
    Short,
    Mine { text_only: bool, recheck: bool },
    Others { ended: bool, by_hand: bool },
}

#[cfg(test)]
impl Seen {
    pub fn pass(self) -> Pass {
        StartRule::seen_pass(self)
    }
}

pub struct RoundHoldsSnap {
    pub now: i64,
    pub plan_reset: Option<i64>,
    pub agy_reset: Option<i64>,
    pub usage_held: Option<(i64, String)>,
    pub day_started: Option<u32>,
    pub other_ready: bool,
}

pub struct StartHeadSnap {
    pub resume_head: String,
    pub background: bool,
    pub asked: bool,
}

pub struct StartRule;

impl StartRule {
    pub fn seen_pass(seen: Seen) -> Pass {
        match seen {
            Seen::Mine {
                text_only: true, ..
            } => Pass::Description,
            Seen::Mine { recheck: true, .. } => Pass::MineRecheck,
            Seen::Mine { .. } => Pass::MineFirst,
            Seen::Others {
                ended: true,
                by_hand: false,
            } => Pass::Recheck,
            Seen::Short | Seen::Others { .. } => Pass::Full,
        }
    }

    pub fn holds_for_entry(snap: &RoundHoldsSnap, rules: &Rules, entry: &Entry) -> Vec<Hold> {
        let now = snap.now;
        let hold = |reason: Reason, until| Hold {
            reason,
            since: now,
            until: Some(until),
            limit: None,
        };
        let mut holds = Vec::new();
        if !snap.other_ready {
            if let Some(reset) = snap.plan_reset.or(snap.agy_reset) {
                holds.push(hold(Reason::Plan, reset));
            }
        }
        if entry.asked.is_none() {
            if let Some(begins) = Day::hours_begin(rules.hours, now) {
                holds.push(hold(Reason::Hours, begins));
            }
        }
        if let Some(until) = entry.quiet_until(rules.quiet).filter(|until| *until > now) {
            holds.push(hold(Reason::Quiet, until));
        }
        if let (Some(max), Some(started)) = (rules.max_per_day, snap.day_started) {
            if started >= max {
                holds.push(hold(Reason::Limit, Day::midnight(now)));
            }
        }
        if !snap.other_ready {
            if let Some((until, limit)) = &snap.usage_held {
                holds.push(Hold {
                    limit: Some(limit.clone()),
                    ..hold(Reason::Usage, *until)
                });
            }
        }
        holds
    }

    pub fn is_resuming(read: &ReadAt<StartHeadSnap>) -> bool {
        let snap = &read.value;
        (snap.background || snap.asked)
            && !snap.resume_head.is_empty()
            && snap.resume_head == read.head_str()
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
