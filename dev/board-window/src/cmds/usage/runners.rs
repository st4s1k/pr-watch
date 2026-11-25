// Which session logs are the runners' (the builds' own sessions) and which are PR Watch's: the ids in `sessions/*.txt.sid`
// and the log's place under the projects folder.
use super::logs::Row;
use super::{World, HOUR};
use crate::cmds::devhome::DevHome;
use jiff::Timestamp;
use std::collections::HashSet;

const BEFORE: i64 = 12 * HOUR; // a session started up to 12 h before the week may reply in it
const JOBS: &str = "-pr-watch-jobs-";

/// Whether a projects folder is PR Watch's own. The names that exist: its checkouts (fixes, channels) `...pr-watch-checkouts...`;
/// the review jobs `-Users-<name>--pr-watch-jobs-<repo>-<n>-review` and `...-review-<n>` (a rerun); the old review jobs
/// `-Users-<name>--pr-watch-jobs-review-<repo>-<n>`
fn is_pr_watch(folder: &str) -> bool {
    if folder.contains("pr-watch-checkouts") {
        return true;
    }
    let Some((_, jobs)) = folder.split_once(JOBS) else {
        return false;
    };
    let tail = jobs.rsplit_once("-review").map(|(_, rest)| rest);
    jobs.starts_with("review-")
        || tail.is_some_and(|rest| {
            rest.is_empty()
                || rest
                    .strip_prefix('-')
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// The runner sessions of a week: the projects folder their logs are under and their ids
pub struct Runners {
    root: String,
    ids: HashSet<String>,
}

impl Runners {
    /// The runner sessions: the lines of `sessions/*.txt.sid` named from 12 h before `begin` on (this Mac's time)
    pub(super) fn of(w: &World, begin: i64) -> Runners {
        let from = Timestamp::from_millisecond(begin - BEFORE)
            .map(|t| {
                t.to_zoned(w.tz.clone())
                    .strftime("%Y%m%d-%H%M%S")
                    .to_string()
            })
            .unwrap_or_default();
        let mut ids = HashSet::new();
        for entry in std::fs::read_dir(DevHome::of(&w.tools).join("sessions"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".txt.sid") || name.starts_with('.') || name < from {
                continue;
            }
            for line in std::fs::read_to_string(entry.path())
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
            {
                ids.insert(line.to_string());
            }
        }
        Runners {
            root: w.projects().to_string_lossy().to_string(),
            ids,
        }
    }

    /// A log's path under the projects folder, in parts
    fn parts_of<'a>(&self, path: &'a str) -> Vec<&'a str> {
        path.get(self.root.len() + 1..)
            .unwrap_or("")
            .split('/')
            .collect()
    }

    /// Whether the log is a runner session's: its own id, or a folder on its way there (a subagent's or a workflow's log
    /// beside the transcript), is one of the ids
    pub(super) fn has(&self, path: &str) -> bool {
        self.parts_of(path)
            .iter()
            .skip(1)
            .any(|p| self.ids.contains(p.strip_suffix(".jsonl").unwrap_or(p)))
    }

    /// The runners' replies and PR Watch's among `rows`
    pub(super) fn split<'a>(&self, rows: &'a [Row]) -> (Vec<&'a Row>, Vec<&'a Row>) {
        let mine = rows.iter().filter(|r| self.has(&r.path)).collect();
        let theirs = rows
            .iter()
            .filter(|r| !self.has(&r.path) && is_pr_watch(self.parts_of(&r.path)[0]))
            .collect();
        (mine, theirs)
    }
}

#[cfg(test)]
#[path = "tests/runners.rs"]
mod tests;
