// The docs sweep inside the release chain (the maintainer, 2026-11-15 01:08: "before release, after tests are green"): after the green
// suite and before the tag, one sweep reads what changed since the last one. Drift in an app page queues one docs item and the cut
// waits for it (up to 3 hours after the item was queued); a sweep that cannot run or fails never stops the release. One sweep per
// release: a sweep begun after the newest tag (a Run now) counts as this release's.
use super::World;
use crate::cmds::docsweep::item::lane_of;
use crate::error::Error;
use serde_json::{Map, Value};

const THREE_HOURS: i64 = 3 * 3600;

/// The docs sweep of a release
pub struct Docs;

impl Docs {
    /// Why the cut waits after the green suite (none: the tag goes). The sweep runs here, once per release
    pub fn step(w: &mut dyn World, head: &str) -> Option<String> {
        if w.docs_swept_at().is_some_and(|at| at > w.tag_at()) {
            return None; // this release has its sweep
        }
        if let Some(why) = w.docs_stopped() {
            w.say(&format!("  docs sweep not run ({why}): release goes"));
            return None;
        }
        match w.docs_sweep(head) {
            Err(why) => w.say(&format!("  docs sweep failed ({why}): release goes")),
            Ok(ids) if ids.is_empty() => w.say("  docs sweep: no drift in an app page"),
            Ok(ids) => {
                w.keep_freeze("app", &ids);
                return Some("  release waits for the docs item the sweep queued".into());
            }
        }
        None
    }

    /// Why the cut waits for the docs item of the release's sweep (none: it is done, or it waited 3 hours). With `look`, no line is said
    pub fn waits(w: &mut dyn World, look: bool) -> Option<String> {
        let listed = w.freeze("app").filter(|ids| !ids.is_empty())?;
        let now = w.queued_now("app")?;
        if !listed.iter().any(|id| now.contains(id)) {
            return None;
        }
        let queued = w.docs_wait_began().unwrap_or(0);
        if w.seconds() - queued >= THREE_HOURS {
            if !look {
                w.say("  release goes out: the docs item waited 3 hours");
            }
            return None;
        }
        Some("  release waits for the docs item of the release's sweep".into())
    }
}

impl Docs {
    /// The ids of the app docs items the release waits for, from the sweep's record (`queued` and `waiting` pages) and the app queue
    /// now. A waiting page has its item queued already. An app page whose item did not queue is an error, not "no drift"
    pub fn app_ids(record: &Map<String, Value>, now: Vec<String>) -> Result<Vec<String>, Error> {
        let on_app = |key: &str, page_of: fn(&Value) -> Option<&str>| {
            record
                .get(key)
                .and_then(Value::as_array)
                .is_some_and(|l| l.iter().filter_map(page_of).any(|p| lane_of(p) == "app"))
        };
        if on_app("queued", Value::as_str) || on_app("waiting", Value::as_str) {
            return Ok(now
                .into_iter()
                .filter(|id| id.starts_with("docs-sweep"))
                .collect());
        }
        if on_app("failed", |e| e.get("page")?.as_str()) {
            return Err(Error::Failed(
                "the docs item of an app page did not queue".into(),
            ));
        }
        Ok(vec![])
    }
}
