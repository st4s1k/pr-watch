// `prw-dev run unpark <app|bugs|tests|tools|refactor> <title> [item file]` (it replaced node's unpark.mjs): a parked item back in
// its queue, as the board's Unpark does it. A pair (<id>.json) of dev/queue/parked/ moves back to its lane through queuedir (unpark),
// whatever the lane. Another item file: its text goes back through queue-add (its place by the queue rule). Exit 1 with why when it
// cannot.
use super::{queueadd, queuedir};
use crate::cmds::devhome::DevHome;
use crate::queue::text::slug;
use crate::reader::items::lanes;
use std::path::Path;

pub const ARGS: &str = "<app|bugs|tests|tools|refactor> <title> [item file]";
pub const HELP: &str = "a parked item back in its queue, as the board's Unpark does it. With an item file: its text goes back through queue-add. Exit 1 with why when it cannot.";

/// The unpark of a queue item, as one type
pub struct Unpark;

impl Unpark {
    fn fail(line: &str) -> i32 {
        eprintln!("{line}");
        1
    }

    /// The call as the command line has it: its exit status
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let (lane, title) = (
            args.first().map_or("", String::as_str),
            args.get(1).map_or("", String::as_str),
        );
        if !(2..=3).contains(&args.len()) || !lanes().any(|(l, _)| l == lane) {
            return Self::fail(&format!("usage: prw-dev run unpark {ARGS}"));
        }
        let back = |name: &str| {
            i32::from(
                queuedir::main(
                    tools,
                    &["unpark".to_string(), lane.to_string(), name.to_string()],
                ) != 0,
            )
        };
        let file = args.get(2).map(String::as_str);
        if lane == "tools" {
            return back(title);
        }
        let root = format!("{}/", DevHome::of(&tools).join("queue").display());
        if let Some(stem) = file
            .filter(|f| f.starts_with(&root))
            .and_then(|f| f.strip_suffix(".json"))
        {
            return back(stem.rsplit('/').next().unwrap_or(stem)); // a pair in the queue folder: it moves, any lane
        }
        let Some(file) = file.filter(|f| Path::new(f).exists()) else {
            return Self::fail(&format!(
                "unpark: no item file to read: {}",
                file.unwrap_or("(none given)")
            ));
        };
        let mut words = vec![slug(title), file.to_string(), "--force".to_string()];
        if lane != "app" {
            words.extend(["--lane".to_string(), lane.to_string()]);
        }
        i32::from(queueadd::main(tools, &words) != 0)
    }
}
