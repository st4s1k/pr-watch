use super::logs::Row;
use super::{World, HOUR};
use crate::cmds::devhome::DevHome;
use jiff::Timestamp;
use std::collections::HashSet;

const BEFORE: i64 = 12 * HOUR;
const JOBS: &str = "-pr-watch-jobs-";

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

pub struct Runners {
    root: String,
    ids: HashSet<String>,
}

impl Runners {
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

    fn parts_of<'a>(&self, path: &'a str) -> Vec<&'a str> {
        path.get(self.root.len() + 1..)
            .unwrap_or("")
            .split('/')
            .collect()
    }

    pub(super) fn has(&self, path: &str) -> bool {
        self.parts_of(path)
            .iter()
            .skip(1)
            .any(|p| self.ids.contains(p.strip_suffix(".jsonl").unwrap_or(p)))
    }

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
