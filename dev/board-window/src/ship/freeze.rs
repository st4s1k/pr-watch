// The bugs and refactor items a release waits for: the ones queued at the last release (the list `freeze` in their lane files).
// The maintainer, 2026-11-09 19:41: "yes" to a release that waits for the bugs queued, not for new ones; 2026-11-13 03:42: the
// refactor items too. The usage gate may hold the builds; a hold over 3 hours, or 3 hours since the last release, lets a release
// out with the items done so far (the maintainer, 2026-11-09 19:45 and 20:01).
use super::World;
use crate::reader::gateheld::GateHeld;
use jiff::Zoned;
use serde_json::Value;

const THREE_HOURS: i64 = 3 * 3600;

/// The queues a release waits for
pub const LISTS: [&str; 2] = ["bugs", "refactor"];

pub type NeedLook<'a> = dyn FnMut(&str) -> Option<(String, Vec<String>)> + 'a;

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

    /// How many of that folder's list are left; with no list yet, a cut keeps the items queued now and holds nothing (`look` keeps none)
    fn count(w: &mut dyn World, folder: &str, look: bool) -> usize {
        if w.freeze(folder).is_none() {
            if !look {
                if let Some(now) = w.queued_now(folder) {
                    w.keep_freeze(folder, &now);
                }
            }
            return 0;
        }
        Self::left(w, folder).map_or(0, |l| l.len())
    }

    /// Why a cut waits (none when it does not): items of a list are left, and no 3-hour rule lets it out. A rule that lets it out is said unless `look`
    pub fn hold(w: &mut dyn World, look: bool) -> Option<String> {
        let (bugs, refactor) = (
            Self::count(w, "bugs", look),
            Self::count(w, "refactor", look),
        );
        if bugs + refactor == 0 {
            return None;
        }
        if let Some(wait) = w.gate_wait() {
            if wait > THREE_HOURS {
                if !look {
                    w.say("  release goes out: the usage gate holds the builds for over 3 hours");
                }
                return None;
            }
            if w.seconds() - w.tag_at() >= THREE_HOURS {
                if !look {
                    w.say("  release goes out: the usage gate holds the builds and the last release is 3 hours old");
                }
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
        Some(format!(
            "  release waits for {} queued at the last release",
            parts.join(" and ")
        ))
    }

    /// A release went out: the items queued now are the lists, and the red suite's and the docs sweep's lists are done
    pub fn reset(w: &mut dyn World) {
        for folder in LISTS {
            if let Some(now) = w.queued_now(folder) {
                w.keep_freeze(folder, &now);
            }
        }
        w.keep_freeze("tests", &[]);
        w.keep_freeze("app", &[]); // the docs item of the release's sweep is done with it
    }

    /// The seconds the usage gate holds the builds still, from its own file (state/gate-held.json): none when it holds nothing, 0
    /// when it names no time
    pub fn gate_wait_in(held: Option<&Value>, now: &Zoned) -> Option<i64> {
        GateHeld::wait(held?, now)
    }

    /// Whether a bug's needs, all the way down, hold an item of the app lane (the feature runner's) that is not done: `look` gives a
    /// not-done item's lane and needs, none for a done or unknown one. A need seen twice ends the walk (a cycle). Such a bug does not
    /// hold the feature runner: it waits for the runner to build that item (2026-11-10: a bug and its app need waited for each other)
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
