use super::clock::Clock;
use super::queue::ShipQueue;
use super::release::ShipRelease;
use crate::reader::gateheld::GateHeld;
use jiff::Zoned;
use serde_json::Value;

const THREE_HOURS: i64 = 3 * 3600;

pub const LISTS: [&str; 1] = ["bugs"];

pub type NeedLook<'a> = dyn FnMut(&str) -> Option<(String, Vec<String>)> + 'a;

pub struct Freeze;

impl Freeze {
    fn buildable(queue: &dyn ShipQueue, folder: &str) -> Option<Vec<String>> {
        let now = queue.queued_now(folder)?;
        let blocked = queue.unmet_needs(folder);
        Some(now.into_iter().filter(|id| !blocked.contains(id)).collect())
    }

    pub fn left(queue: &dyn ShipQueue, folder: &str) -> Option<Vec<String>> {
        let now = Self::buildable(queue, folder)?;
        let Some(listed) = queue.freeze(folder) else {
            queue.keep_freeze(folder, &now);
            return Some(now);
        };
        Some(now.into_iter().filter(|id| listed.contains(id)).collect())
    }

    fn count(queue: &dyn ShipQueue, folder: &str, look: bool) -> usize {
        if queue.freeze(folder).is_none() {
            if !look {
                if let Some(now) = Self::buildable(queue, folder) {
                    queue.keep_freeze(folder, &now);
                }
            }
            return 0;
        }
        let held = queue.held_by_hand(folder);
        Self::left(queue, folder).map_or(0, |l| l.iter().filter(|id| !held.contains(id)).count())
    }

    pub fn hold(
        clock: &dyn Clock,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        look: bool,
    ) -> Option<String> {
        let bugs = Self::count(queue, "bugs", look);
        if bugs == 0 {
            return None;
        }
        if let Some(wait) = clock.gate_wait() {
            if wait > THREE_HOURS {
                if !look {
                    release.say(
                        "  release goes out: the usage gate holds the builds for over 3 hours",
                    );
                }
                return None;
            }
            if clock.seconds() - clock.tag_at() >= THREE_HOURS {
                if !look {
                    release.say("  release goes out: the usage gate holds the builds and the last release is 3 hours old");
                }
                return None;
            }
        }
        let plural = if bugs == 1 { "" } else { "s" };
        Some(format!(
            "  release waits for {bugs} bug{plural} queued at the last release"
        ))
    }

    pub fn reset(queue: &dyn ShipQueue) {
        for folder in LISTS {
            if let Some(now) = Self::buildable(queue, folder) {
                queue.keep_freeze(folder, &now);
            }
        }
        queue.keep_freeze("tests", &[]);
        queue.keep_freeze("app", &[]);
    }

    pub fn gate_wait_in(held: Option<&Value>, now: &Zoned) -> Option<i64> {
        GateHeld::wait(held?, now)
    }

    pub fn needs_app_item(needs: &[String], look: &mut NeedLook<'_>) -> bool {
        let id_of = |n: &String| crate::reader::parts::need_of(n).0.to_string();
        let mut seen: Vec<String> = vec![];
        let mut todo: Vec<String> = needs.iter().map(id_of).collect();
        while let Some(id) = todo.pop() {
            if seen.contains(&id) {
                continue;
            }
            if let Some((lane, more)) = look(&id) {
                if lane == "app" {
                    return true;
                }
                todo.extend(more.iter().map(id_of));
            }
            seen.push(id);
        }
        false
    }
}
