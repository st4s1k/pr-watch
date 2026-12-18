use super::files;
use super::told::Told;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::queue::pairs::Pairs;
use crate::queue::Queue;
use crate::reader::lanes::{is_start, split, start_item, tagged};
use crate::reader::log::PastLog;
use crate::reader::Kept;
use crate::ship::lane::Lane;
use std::path::Path;

pub struct PartBuilt;

impl PartBuilt {
    pub fn part_built(
        lines: &[String],
        parts: impl Fn(&str) -> usize,
        n: &str,
        words: &str,
    ) -> Result<String, Error> {
        let no = |why: String| Err(Error::Refused(format!("part-built: {why}")));
        let Some(start) = lines.iter().rev().find(|l| is_start(l)) else {
            return no("this lane started no item".into());
        };
        let title = start_item(start).trim().to_string();
        let total = parts(&title);
        if total < 2 {
            return no(format!("{title} is no fold"));
        }
        let digits = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
        let part = if digits {
            n.parse::<usize>().unwrap_or(0)
        } else {
            0
        };
        if part < 1 || part > total {
            return no(format!("part {n} is not 1..{total}"));
        }
        if words.trim().is_empty() {
            return no("no words".into());
        }
        Ok(format!("  part {part} of {total} built: {}", words.trim()))
    }

    pub fn run_on(q: &Queue, lane: &str, worker: &str, args: &[String], today: &str) -> Told {
        let [n, words @ ..] = args else {
            return Self::usage();
        };
        if words.is_empty() {
            return Self::usage();
        }
        let own = Lane::of(lane, worker, "", "");
        let key = if lane.is_empty() { "queue" } else { lane };
        let log = PastLog {
            path: &DevHome::of(&q.tools).join("state/queue.log"),
        }
        .lines(&mut Kept::default(), today);
        let lines = if own.worker >= 2 {
            tagged(&log, &own.tag)
        } else {
            split(&log)
                .into_iter()
                .find(|(k, _)| *k == key)
                .map(|(_, lines)| lines)
                .unwrap_or_default()
        };
        let folder =
            crate::snapshot::Snapshot::folder(if lane.is_empty() { "queue" } else { lane });
        let parts = |title: &str| {
            let item = q
                .find(folder, title, "queued", false)
                .and_then(|name| q.pairs.read(&Pairs::rel_of("queued", folder, &name)).ok());
            item.and_then(|i| crate::reader::parts::total_of_item(&q.pairs.md(&i)))
                .and_then(|t| usize::try_from(t).ok())
                .unwrap_or(0)
        };
        match Self::part_built(&lines, parts, n, &words.join(" ")) {
            Ok(line) => {
                files::say(&q.tools, &format!("{}{line}", own.tag));
                Told::said(String::new())
            }
            Err(why) => Told::failed(1, why.to_string()),
        }
    }

    fn usage() -> Told {
        Told::failed(2, "usage: prw-dev run part-built <N> <words>".into())
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let env = |name: &str| std::env::var(name).unwrap_or_default();
        let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
        Self::run_on(
            &Queue::at(tools),
            &env("LANE"),
            &env("WORKER"),
            args,
            &today,
        )
        .print()
    }
}
