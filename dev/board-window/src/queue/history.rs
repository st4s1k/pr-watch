use super::branch::Branch;
use super::pairs::Pairs;
use super::Queue;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::control::stopworld::RealEnds;
use crate::control::worker::LaneWorker;
use crate::reader::building::{held_item, open_start};
use crate::reader::items::same_title;
use crate::reader::lanes::{split, stamp_at, start_item};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const REPEAT_SECS: i64 = 12 * 3600;

#[derive(Clone)]
pub struct History {
    pub(crate) tools: PathBuf,
    pub(crate) branch: Branch,
}

impl History {
    pub fn say(&self, line: &str) {
        self.branch.say(line);
    }

    pub fn not_queued(&self, line: &str) {
        let text = format!("  not queued: {line}");
        let log = fs::read_to_string(DevHome::of(&self.tools).join("state/queue.log"))
            .unwrap_or_default();
        let now = jiff::Timestamp::now().as_second();
        let said = log.lines().rev().take(300).any(|l| {
            l.get(16..).is_some_and(|t| t.trim() == text.trim())
                && stamp_at(l).is_some_and(|at| now - at.as_second() < REPEAT_SECS)
        });
        if !said {
            files::say(&self.tools, &text);
        }
    }

    pub(crate) fn moved(&self, lane: &str, title: &str, from: &str, to: &str, why: &str) {
        self.say(&format!(
            "{lane}: {title}: {from} → {to} ({why}) by {}",
            Queue::by()
        ));
    }

    fn any_lane_log(&self, lane: &str, check: impl Fn(&[String]) -> bool) -> bool {
        let Ok(log) = fs::read_to_string(DevHome::of(&self.tools).join("state/queue.log")) else {
            return false;
        };
        let log: Vec<String> = log.split('\n').map(str::to_string).collect();
        let state = match lane {
            "tests" => "testfix",
            "refactor" => "refactor",
            "bugs" => "bugs",
            "tools" => "tools",
            _ => "queue",
        };
        split(&log)
            .iter()
            .filter(|(key, _)| {
                *key == state || LaneWorker::of_key(key).is_some_and(|b| b.row.1 == state)
            })
            .any(|(_, lines)| check(lines))
    }

    pub fn is_building(&self, lane: &str, title: &str) -> bool {
        self.any_lane_log(lane, |lines| {
            open_start(lines).is_some_and(|at| {
                super::text::no_dots(&start_item(&lines[at])) == super::text::no_dots(title)
            })
        })
    }

    pub fn is_held(&self, lane: &str, title: &str) -> bool {
        self.any_lane_log(lane, |lines| {
            held_item(lines).is_some_and(|(item, _, _)| {
                super::text::no_dots(&item) == super::text::no_dots(title)
            })
        })
    }

    pub fn shipped_shas(&self, lane: &str, title: &str) -> Vec<String> {
        let log = self
            .branch
            .git(&["log", "--format=%s", "--", lane, &format!("done/{lane}")])
            .stdout;
        let done = |subject: &str| {
            let (named, sha) = subject
                .strip_prefix("done: ")?
                .strip_suffix(')')?
                .rsplit_once(" (")?;
            let hex = !sha.is_empty() && sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
            (hex && !named.is_empty() && super::text::no_dots(named) == super::text::no_dots(title))
                .then(|| sha.to_string())
        };
        log.lines().filter_map(done).collect()
    }

    pub fn was_done(&self, lane: &str, start: &str) -> bool {
        let file = Pairs::rel_of("done", lane, start);
        !self.shipped_shas(lane, start).is_empty()
            || !self
                .branch
                .git(&["log", "-1", "--format=%H", "--", &file])
                .stdout
                .trim()
                .is_empty()
    }

    pub fn shipped(&self, q: &Queue, lane: &str, name: &str, title: &str) -> Vec<String> {
        let rel = Pairs::rel_of("done", lane, name);
        let Ok(item) = q.pairs.read(&rel) else {
            return vec![];
        };
        let listed: HashSet<String> = q
            .waiting()
            .iter()
            .flat_map(|(_, w)| Pairs::files_of("", w))
            .collect();
        for file in Pairs::files_of(&rel, &item)
            .iter()
            .filter(|p| !listed.contains(*p))
        {
            let _ = fs::remove_file(q.pairs.root.join(file));
        }
        q.retarget(&[name], None, &format!("waits for {title} done"))
    }

    pub fn parked_session_pids(
        &self,
        lane: &str,
        title: &str,
        is_ours: impl Fn(&Path, i32) -> bool,
    ) -> Vec<i32> {
        let Ok(entries) = fs::read_dir(DevHome::of(&self.tools).join("sessions")) else {
            return vec![];
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "pid"))
            .collect();
        files.sort();
        files
            .into_iter()
            .filter_map(|file| {
                let item = fs::read_to_string(file.with_extension("item")).ok()?;
                let mut lines = item.lines();
                let item_lane = lines.next().unwrap_or("").trim();
                let item_title = lines.next().unwrap_or("").trim();
                if item_lane != lane || item_title.is_empty() || !same_title(item_title, title) {
                    return None;
                }
                let pid = fs::read_to_string(&file)
                    .ok()?
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|p| *p > 0)?;
                is_ours(&file, pid).then_some(pid)
            })
            .collect()
    }

    pub(crate) fn end_parked_sessions(&self, lane: &str, title: &str) {
        for pid in self.parked_session_pids(lane, title, RealEnds::still_ours) {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }
}
