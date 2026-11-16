// The bugs and refactor items a release waits for: the ones queued at the last release (the list `freeze` in their lane files).
// The maintainer, 2026-11-09 19:41: "yes" to a release that waits for the bugs queued, not for new ones; 2026-11-13 03:42: the
// refactor items too. The usage gate may hold the builds; a hold over 3 hours, or 3 hours since the last release, lets a release
// out with the items done so far (the maintainer, 2026-11-09 19:45 and 20:01).
use super::World;
use crate::loops::pass::room_end;
use crate::reader::lanes;
use jiff::Zoned;

const THREE_HOURS: i64 = 3 * 3600;

/// The queues a release waits for
pub const LISTS: [&str; 2] = ["bugs", "refactor"];

/// The lists a release waits for
pub struct Freeze;

impl Freeze {
    /// The listed items of that queue folder still queued; none when the look failed. No list yet: the items queued now are the list
    pub fn left(w: &mut dyn World, folder: &str) -> Option<Vec<String>> {
        let now = w.queued_now(folder)?;
        let Some(listed) = w.freeze(folder) else {
            w.keep_freeze(folder, &now);
            return Some(now);
        };
        Some(now.into_iter().filter(|id| listed.contains(id)).collect())
    }

    /// How many of that folder's list are left; a folder with no list yet gets one (the items queued now) and holds nothing
    fn count(w: &mut dyn World, folder: &str) -> usize {
        if w.freeze(folder).is_none() {
            if let Some(now) = w.queued_now(folder) {
                w.keep_freeze(folder, &now);
            }
            return 0;
        }
        Self::left(w, folder).map_or(0, |l| l.len())
    }

    /// Why a cut waits (none when it does not): items of a list are left, and no 3-hour rule lets it out. A rule that lets it out is said
    pub fn hold(w: &mut dyn World) -> Option<String> {
        let (bugs, refactor) = (Self::count(w, "bugs"), Self::count(w, "refactor"));
        if bugs + refactor == 0 {
            return None;
        }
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
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let mut parts = vec![];
        if bugs > 0 {
            parts.push(format!("{bugs} bug{}", plural(bugs)));
        }
        if refactor > 0 {
            parts.push(format!("{refactor} refactor item{}", plural(refactor)));
        }
        Some(format!("  release waits for {} queued at the last release", parts.join(" and ")))
    }

    /// A release went out: the items queued now are the lists, and the red suite's list is done
    pub fn reset(w: &mut dyn World) {
        for folder in LISTS {
            if let Some(now) = w.queued_now(folder) {
                w.keep_freeze(folder, &now);
            }
        }
        w.keep_freeze("tests", &[]);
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

    /// Whether a bug's needs, all the way down, hold an item of the app lane (the feature runner's) that is not done: `look` gives a
    /// not-done item's lane and needs, none for a done or unknown one. A need seen twice ends the walk (a cycle). Such a bug does not
    /// hold the feature runner: it waits for the runner to build that item (2026-11-10: a bug and its app need waited for each other)
    pub fn needs_app_item(needs: &[String], look: &mut dyn FnMut(&str) -> Option<(String, Vec<String>)>) -> bool {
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
