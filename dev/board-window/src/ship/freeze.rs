// The bugs a release waits for: the ones queued at the last release (the list `freeze` in the bug runner's lane file; the
// maintainer, 2026-11-09 19:41: "yes" to a release that waits for the bugs queued, not for new ones). The usage gate may hold
// the builds; a hold over 3 hours, or 3 hours since the last release, lets a release out with the bugs done so far (the
// maintainer, 2026-11-09 19:45 and 20:01).
use super::World;
use crate::loops::pass::room_end;
use crate::reader::lanes;
use jiff::Zoned;

const THREE_HOURS: i64 = 3 * 3600;

/// The listed bugs still queued; none when the look failed. No list yet: the bugs queued now are the list
pub fn left(w: &mut dyn World) -> Option<Vec<String>> {
    let now = w.bugs_now()?;
    let Some(listed) = w.freeze() else {
        w.keep_freeze(&now);
        return Some(now);
    };
    Some(now.into_iter().filter(|id| listed.contains(id)).collect())
}

/// Why a cut waits ("" when it does not): bugs of the list are left, and no 3-hour rule lets it out. A rule that lets it out is said
pub fn hold(w: &mut dyn World) -> Option<String> {
    if w.freeze().is_none() {
        reset(w); // no list yet: the bugs queued now are the list, and nothing waits
        return None;
    }
    let left = left(w).filter(|l| !l.is_empty())?;
    if let Some(wait) = w.gate_wait() {
        if wait > THREE_HOURS {
            w.say("  release goes out: the usage gate holds the builds for over 3 hours");
            return None;
        }
        if w.seconds() - w.tag_at() >= THREE_HOURS {
            w.say("  release goes out: the usage gate holds the builds and the last release is 3 hours old");
            return None;
        }
    }
    let n = left.len();
    Some(format!("  release waits for {n} bug{} queued at the last release", if n == 1 { "" } else { "s" }))
}

/// A release went out: the bugs queued now are the list
pub fn reset(w: &mut dyn World) {
    if let Some(now) = w.bugs_now() {
        w.keep_freeze(&now);
    }
}

/// The seconds the usage gate holds the bug runner's builds still, from queue.log's lines: none when it is not paused, 0 when its
/// note names no time
pub fn gate_wait_in(log: &str, now: &Zoned) -> Option<i64> {
    let lines: Vec<String> = log.lines().map(String::from).collect();
    let all = lanes::split(&lines);
    let (_, bugs) = all.iter().find(|(key, _)| *key == "bugs")?;
    let paused = lanes::paused(bugs)?;
    Some(room_end(&paused.until, now).map_or(0, |end| (end.timestamp().as_second() - now.timestamp().as_second()).max(0)))
}
