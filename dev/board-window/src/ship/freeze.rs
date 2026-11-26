use super::World;
use crate::reader::gateheld::GateHeld;
use jiff::Zoned;
use serde_json::Value;

const THREE_HOURS: i64 = 3 * 3600;

pub const LISTS: [&str; 2] = ["bugs", "refactor"];

pub type NeedLook<'a> = dyn FnMut(&str) -> Option<(String, Vec<String>)> + 'a;

pub struct Freeze;

impl Freeze {
    fn buildable(w: &mut dyn World, folder: &str) -> Option<Vec<String>> {
        let now = w.queued_now(folder)?;
        let blocked = w.unmet_needs(folder);
        Some(now.into_iter().filter(|id| !blocked.contains(id)).collect())
    }

    pub fn left(w: &mut dyn World, folder: &str) -> Option<Vec<String>> {
        let now = Self::buildable(w, folder)?;
        let Some(listed) = w.freeze(folder) else {
            w.keep_freeze(folder, &now);
            return Some(now);
        };
        Some(now.into_iter().filter(|id| listed.contains(id)).collect())
    }

    fn count(w: &mut dyn World, folder: &str, look: bool) -> usize {
        if w.freeze(folder).is_none() {
            if !look {
                if let Some(now) = Self::buildable(w, folder) {
                    w.keep_freeze(folder, &now);
                }
            }
            return 0;
        }
        Self::left(w, folder).map_or(0, |l| l.len())
    }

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

    pub fn reset(w: &mut dyn World) {
        for folder in LISTS {
            if let Some(now) = Self::buildable(w, folder) {
                w.keep_freeze(folder, &now);
            }
        }
        w.keep_freeze("tests", &[]);
        w.keep_freeze("app", &[]);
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
