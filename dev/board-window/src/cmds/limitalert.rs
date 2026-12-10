use super::files::say;
use super::usage::World;
use crate::cmds::devhome::DevHome;
use crate::reader::quota::Quota;
use crate::reader::sources::Pool;
use crate::session::quota::PoolQuota;
use jiff::Timestamp;
use lazy_regex::regex;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(300);

pub struct LimitAlert;

impl LimitAlert {
    fn read_from(log: &Path, start: u64) -> (String, u64) {
        let Ok(mut file) = File::open(log) else {
            return (String::new(), start);
        };
        let size = file.metadata().map_or(start, |m| m.len());
        let from = if start > size { 0 } else { start };
        let mut bytes = Vec::new();
        let _ = file
            .seek(SeekFrom::Start(from))
            .and_then(|_| file.read_to_end(&mut bytes));
        (String::from_utf8_lossy(&bytes).to_string(), size)
    }

    pub fn check(
        seven_day_reason: Option<&str>,
        added_log: &str,
        quota: Option<&Quota>,
        now: Timestamp,
    ) -> Option<String> {
        let limited = regex!(r"(?i)usage limit|hit your .*limit|limit reached");
        if let Some(reason) = seven_day_reason.filter(|r| !r.is_empty()) {
            return Some(format!(
                "the week's limit is reached ({reason}); press Full reset to go on"
            ));
        }
        if limited.is_match(added_log) {
            return Some(
                "a runner session hit the usage limit; press Full reset to go on".to_string(),
            );
        }
        let exhausted: Vec<&str> = [
            (Pool::Claude, "Antigravity Claude"),
            (Pool::Gemini, "Antigravity Gemini"),
        ]
        .into_iter()
        .filter(|(pool, _)| quota.is_some_and(|q| PoolQuota::exhausted_at(q, *pool, now)))
        .map(|(_, label)| label)
        .collect();
        if !exhausted.is_empty() {
            return Some(format!(
                "{} pool reached the usage limit",
                exhausted.join(" and ")
            ));
        }
        None
    }

    fn notify(tools: &Path, text: &str) {
        let shown = text.replace('\\', "\\\\").replace('"', "\\\"");
        let _ = Command::new("osascript").args(["-e", &format!("display notification \"{shown}\" with title \"PR Watch usage\" sound name \"Glass\"")]).status();
        say(tools, &format!("usage alert: {text}"));
    }

    pub fn read_quota(state_dir: &Path) -> Option<Quota> {
        if !crate::session::masters::Masters::of(state_dir).any_agy() {
            return None;
        }
        crate::reader::quota::read_file(state_dir)
    }

    pub fn main(tools: &Path) -> i32 {
        let (world, log) = (
            World::real(tools),
            DevHome::of(tools).join("state/queue.log"),
        );
        let state_dir = DevHome::of(tools).join("state");
        let mut start = std::fs::metadata(&log).map_or(0, |m| m.len());
        loop {
            let reason = (world.fetch)().ok().and_then(|v| {
                v["seven_day"]["locked_reason"]
                    .as_str()
                    .filter(|r| !r.is_empty())
                    .map(str::to_string)
            });
            let (added, size) = Self::read_from(&log, start);
            start = size;
            let quota = Self::read_quota(&state_dir);
            if let Some(why) =
                Self::check(reason.as_deref(), &added, quota.as_ref(), Timestamp::now())
            {
                Self::notify(tools, &why);
                return 0;
            }
            std::thread::sleep(EVERY);
        }
    }
}
