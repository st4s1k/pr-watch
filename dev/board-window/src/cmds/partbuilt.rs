// A fold's build says it finished part N (`part-built <N> <words>`): one line in queue.log in its lane's style, which the board's
// In flight row shows as "part N of M". The fold is the item the lane started last: its "start:" line may be in a kept day, so
// the archive is read too.
use super::files;
use super::told::Told;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::queue::pairs::Pairs;
use crate::queue::Queue;
use crate::reader::lanes::{split, start_item, tagged};
use crate::reader::log::PastLog;
use crate::reader::Kept;
use crate::ship::lane::Lane;
use std::path::Path;

/// The part-built line of a queue item, as one type
pub struct PartBuilt;

impl PartBuilt {
    /// The line to say for part `n` of the fold these lines started last (`parts`: an item's part files by its title, 0 when the
    /// lane has no such item), or why nothing is said
    pub fn part_built(
        lines: &[String],
        parts: impl Fn(&str) -> usize,
        n: &str,
        words: &str,
    ) -> Result<String, Error> {
        let no = |why: String| Err(Error::Refused(format!("part-built: {why}")));
        let Some(start) = lines.iter().rev().find(|l| l.contains(" start: ")) else {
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

    /// `part-built <N> <words>` for the runner of `lane` (LANE: "" is the feature runner) and its `builder` ("2" and up: a build
    /// lane's other builders), `today` as "2026-11-06": 0 said in queue.log, 1 why not on stderr, 2 a wrong call
    pub fn run_on(q: &Queue, lane: &str, builder: &str, args: &[String], today: &str) -> Told {
        let [n, words @ ..] = args else {
            return Self::usage();
        };
        if words.is_empty() {
            return Self::usage();
        }
        let own = Lane::of(lane, builder, "", ""); // builder n's tag and log key, by the one rule
        let key = if lane.is_empty() { "queue" } else { lane };
        let log = PastLog {
            path: &DevHome::of(&q.tools).join("state/queue.log"),
        }
        .lines(&mut Kept::default(), today);
        let lines = if own.builder >= 2 {
            tagged(&log, &own.tag)
        } else {
            split(&log)
                .into_iter()
                .find(|(k, _)| *k == key)
                .map(|(_, lines)| lines)
                .unwrap_or_default()
        };
        let folder = crate::read::folder(if lane.is_empty() { "queue" } else { lane });
        let parts = |title: &str| {
            let item = q
                .find(folder, title, "queued", false)
                .and_then(|name| q.pairs.read(&Pairs::rel_of("queued", folder, &name)).ok());
            item.map_or(0, |i| i.content.len())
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

    /// The command for the runner this build session belongs to (LANE and BUILDER in its environment)
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let env = |name: &str| std::env::var(name).unwrap_or_default();
        let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
        Self::run_on(
            &Queue::at(tools),
            &env("LANE"),
            &env("BUILDER"),
            args,
            &today,
        )
        .print()
    }
}
