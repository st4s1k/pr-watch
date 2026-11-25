// `prw-dev run limit-alert`: one macOS notification when the week's Claude limit really blocks (the maintainer,
// 2026-10-07: "notify me when usage runs out"). Every 5 min it reads the live usage (Claude Code's own login, usage::plan::Login)
// and the runners' log; it notifies once and ends when the week is locked (seven_day.locked_reason set) or a runner
// session logs a usage limit. The week showing 100 % alone does not count: it kept working at 100 %.
// It loops and puts a notification on the screen, so it has no test.
use super::files::say;
use super::usage::World;
use crate::cmds::devhome::DevHome;
use regex::Regex;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(300); // between two looks

/// The limit alert, as one type
pub struct LimitAlert;

impl LimitAlert {
    /// queue.log from byte `start` on, as text, and its size now (a log that is shorter than `start` was moved at midnight:
    /// today's file starts over, so it is read from its first byte)
    fn read_from(log: &Path, start: u64) -> (String, u64) {
        let Ok(mut file) = File::open(log) else {
            return (String::new(), start);
        }; // between the midnight move and the new file: look again later
        let size = file.metadata().map_or(start, |m| m.len());
        let from = if start > size { 0 } else { start };
        let mut bytes = Vec::new();
        let _ = file
            .seek(SeekFrom::Start(from))
            .and_then(|_| file.read_to_end(&mut bytes));
        (String::from_utf8_lossy(&bytes).to_string(), size)
    }

    /// The notification, and its line in queue.log
    fn notify(tools: &Path, text: &str) {
        let shown = text.replace('\\', "\\\\").replace('"', "\\\"");
        let _ = Command::new("osascript").args(["-e", &format!("display notification \"{shown}\" with title \"Claude usage\" sound name \"Glass\"")]).status();
        say(tools, &format!("usage alert: {text}"));
    }

    /// Looks every 5 min until the limit blocks, then says so once
    pub fn main(tools: &Path) -> i32 {
        let limited =
            Regex::new(r"(?i)usage limit|hit your .*limit|limit reached").expect("a fixed pattern");
        let (world, log) = (
            World::real(tools),
            DevHome::of(&tools).join("state/queue.log"),
        );
        let mut start = std::fs::metadata(&log).map_or(0, |m| m.len());
        loop {
            let reason = (world.fetch)().ok().and_then(|v| {
                v["seven_day"]["locked_reason"]
                    .as_str()
                    .filter(|r| !r.is_empty())
                    .map(str::to_string)
            });
            let mut why = reason
                .map(|r| format!("the week's limit is reached ({r}); press Full reset to go on"));
            let (added, size) = Self::read_from(&log, start);
            start = size;
            if why.is_none() && limited.is_match(&added) {
                why = Some(
                    "a runner session hit the usage limit; press Full reset to go on".to_string(),
                );
            }
            if let Some(why) = why {
                Self::notify(tools, &why);
                return 0;
            }
            std::thread::sleep(EVERY);
        }
    }
}
