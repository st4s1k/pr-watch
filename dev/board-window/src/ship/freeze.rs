use super::clock::Clock;
use super::queue::ShipQueue;
use super::release::ShipRelease;
use crate::reader::gateheld::GateHeld;
use crate::reader::when::When;
use jiff::{tz::TimeZone, Timestamp, Zoned};
use serde_json::Value;

const THREE_HOURS: i64 = 3 * 3600;
const TWELVE_HOURS: i64 = 12 * 3600;

pub const LISTS: [&str; 1] = ["bugs"];

pub struct Freeze;

impl Freeze {
    fn buildable(queue: &dyn ShipQueue, folder: &str) -> Option<Vec<String>> {
        let now = queue.queued_now(folder)?;
        let blocked = queue.unmet_needs(folder);
        Some(now.into_iter().filter(|id| !blocked.contains(id)).collect())
    }

    fn keep_buildable(queue: &dyn ShipQueue, folder: &str) {
        if let Some(now) = Self::buildable(queue, folder) {
            queue.keep_freeze(folder, &now);
        }
    }

    pub fn count(queue: &dyn ShipQueue, folder: &str) -> Option<usize> {
        let now = Self::buildable(queue, folder)?;
        let listed = queue.freeze(folder).unwrap_or_else(|| {
            queue.keep_freeze(folder, &now);
            now.clone()
        });
        let held = queue.held_by_hand(folder);
        let holds = |id: &&String| listed.contains(id) && !held.contains(id);
        Some(now.iter().filter(holds).count())
    }

    fn count_for_release(queue: &dyn ShipQueue, folder: &str, look: bool) -> Option<usize> {
        if queue.freeze(folder).is_some() {
            return Self::count(queue, folder);
        }
        if !look {
            Self::keep_buildable(queue, folder);
        }
        Some(0)
    }

    pub fn hold(
        clock: &dyn Clock,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        look: bool,
    ) -> Option<String> {
        let bugs = Self::count_for_release(queue, "bugs", look);
        if bugs == Some(0) {
            return None;
        }
        let gate = clock.gate_wait();
        if gate.is_some_and(|wait| wait > THREE_HOURS) {
            if !look {
                release.say("  release goes out: the usage gate holds the builds for over 3 hours");
            }
            return None;
        }
        let end = clock
            .tag_at()
            .map(|tag_at| Self::wait_end(tag_at, gate.is_some()));
        if end.is_some_and(|end| end <= clock.seconds()) {
            if !look {
                release.say(&Self::out_line(gate.is_some(), bugs));
            }
            return None;
        }
        let Some(bugs) = bugs else {
            return Some("  release waits: the bugs lane could not be read".to_string());
        };
        let plural = if bugs == 1 { "" } else { "s" };
        let until = end.map_or(String::new(), |end| Self::until(end, clock.seconds()));
        Some(format!(
            "  release waits for {bugs} bug{plural} queued at the last release{until}"
        ))
    }

    pub fn wait_end(tag_at: i64, gate_holds: bool) -> i64 {
        tag_at
            + if gate_holds {
                THREE_HOURS
            } else {
                TWELVE_HOURS
            }
    }

    fn until(end: i64, now: i64) -> String {
        let at = |seconds| Timestamp::from_second(seconds).unwrap_or_default();
        let end = When::day_and_hm(at(end), &at(now).to_zoned(TimeZone::system()));
        format!(", until {end} at the latest")
    }

    fn out_line(gate_holds: bool, bugs: Option<usize>) -> String {
        if gate_holds {
            return "  release goes out: the usage gate holds the builds and the last release is 3 hours old".into();
        }
        let left = match bugs {
            None => "the bugs lane could not be read".to_string(),
            Some(1) => "1 bug of its list is left".to_string(),
            Some(bugs) => format!("{bugs} bugs of its list are left"),
        };
        format!("  release goes out: the last release is 12 hours old, {left}")
    }

    pub fn reset(queue: &dyn ShipQueue) {
        for folder in LISTS {
            Self::keep_buildable(queue, folder);
        }
        queue.keep_freeze("tests", &[]);
        queue.keep_freeze("app", &[]);
    }

    pub fn gate_wait_in(held: Option<&Value>, now: &Zoned) -> Option<i64> {
        GateHeld::wait(held?, now)
    }
}
