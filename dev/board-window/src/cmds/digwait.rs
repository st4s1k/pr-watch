use super::devhome::DevHome;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

pub struct DigWait;

const DEFAULT_MINUTES: u64 = 60;
const POLL: Duration = Duration::from_secs(5);

impl DigWait {
    pub const ARGS: &str = "<topic> [--minutes <N>]";
    pub const HELP: &str = "waits until state/queue.log has an end line for that topic's dig, prints it and exits 0; after the limit (60 min by default) exits 1.";

    fn after_marker<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
        let mut from = 0;
        while let Some(rel) = line[from..].find(marker) {
            let at = from + rel;
            let boundary = at == 0
                || line[..at]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace);
            if boundary {
                return Some(&line[at + marker.len()..]);
            }
            from = at + marker.len();
        }
        None
    }

    fn starts_with_word(rest: &str, word: &str) -> bool {
        rest.strip_prefix(word)
            .is_some_and(|after| after.is_empty() || after.starts_with(char::is_whitespace))
    }

    pub fn is_end_line(line: &str, topic: &str) -> bool {
        if topic.is_empty() {
            return false;
        }
        if let Some(rest) = Self::after_marker(line, "dig done: ") {
            return rest.trim_end() == topic;
        }
        if let Some(rest) = Self::after_marker(line, "dig parked: ") {
            return Self::starts_with_word(rest, topic);
        }
        if let Some(rest) = Self::after_marker(line, "dig dropped: topic ") {
            return rest
                .strip_prefix(topic)
                .and_then(|after| after.strip_prefix(' '))
                .is_some_and(|word| !word.trim().is_empty());
        }
        false
    }

    fn scan_new(log: &Path, offset: &mut u64, topic: &str) -> Option<String> {
        let len = fs::metadata(log).ok()?.len();
        if len < *offset {
            *offset = 0;
        }
        if len == *offset {
            return None;
        }
        let mut file = File::open(log).ok()?;
        file.seek(SeekFrom::Start(*offset)).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        *offset += bytes.len() as u64;
        let text = String::from_utf8_lossy(&bytes);
        text.lines()
            .find(|line| Self::is_end_line(line, topic))
            .map(ToString::to_string)
    }

    pub fn wait(log: &Path, topic: &str, limit: Duration, poll: Duration) -> Option<String> {
        let mut offset = fs::metadata(log).map_or(0, |m| m.len());
        let start = Instant::now();
        loop {
            if let Some(line) = Self::scan_new(log, &mut offset, topic) {
                return Some(line);
            }
            let elapsed = start.elapsed();
            if elapsed >= limit {
                return None;
            }
            thread::sleep(poll.min(limit.saturating_sub(elapsed)));
        }
    }

    fn parse(args: &[String]) -> Option<(&str, u64)> {
        let topic = args.first()?.as_str();
        if topic.is_empty() || topic.starts_with('-') {
            return None;
        }
        match &args[1..] {
            [] => Some((topic, DEFAULT_MINUTES)),
            [flag, value] if flag == "--minutes" => Some((topic, value.parse().ok()?)),
            _ => None,
        }
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let Some((topic, minutes)) = Self::parse(args) else {
            eprintln!("usage: prw-dev run dig-wait <topic> [--minutes <N>]");
            return 2;
        };
        let log = DevHome::of(tools).join("state/queue.log");
        if let Some(line) = Self::wait(&log, topic, Duration::from_secs(minutes * 60), POLL) {
            println!("{line}");
            0
        } else {
            eprintln!("dig-wait: no end line for {topic} after {minutes} min");
            1
        }
    }
}
