// The guard's note-time rule: a note written into dev/topics/ or dev/memory/ whose time is later than the clock is
// refused (the maintainer, 2026-11-06: the dev chat guessed times ahead of `date` seven times on 2026-11-05 and 06). Only
// the times a note leads with are read: a bullet's "- HH:MM", a heading's "(date HH:MM)", "Opened: date HH:MM", and the
// "(date HH:MM)" after a line's first words. Quoted lines and times inside a sentence are not read.
use jiff::civil::{Date, DateTime};
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

const DATE: &str = r"(?P<d>\d{4}-\d{2}-\d{2})";
const TIME: &str = r"(?P<h>\d{2}):(?P<m>\d{2})";

/// The four note-head shapes; each names the time h:m and, when it has one, the date d
fn heads() -> &'static [Regex] {
    static HEADS: OnceLock<Vec<Regex>> = OnceLock::new();
    HEADS.get_or_init(|| {
        [
            format!(r"^- {TIME}(?: \({DATE}\))?(?:[.,\s]|$)"),
            format!(r"^##.*\({DATE} {TIME}\)"),
            format!(r"Opened: {DATE} {TIME}"),
            format!(r"^(?:- )?\w[^()>]{{0,60}}?\({DATE} {TIME}\)"),
        ]
        .iter()
        .map(|p| Regex::new(p).expect("note-time pattern"))
        .collect()
    })
}

/// The refusal for this Bash, Write or Edit call, or None: it writes into dev/topics/ or dev/memory/ a note time past `now`
pub fn refusal(tool: &str, input: &Value, now: DateTime) -> Option<String> {
    let text = |k: &str| input.get(k).and_then(Value::as_str);
    let (target, body) = match tool {
        "Bash" => (text("command")?, text("command")?),
        "Write" => (text("file_path")?, text("content")?),
        "Edit" => (text("file_path")?, text("new_string")?),
        _ => return None,
    };
    if !["dev/topics/", "dev/memory/"].iter().any(|d| target.contains(d)) {
        return None;
    }
    body.lines().filter(|l| !l.trim_start().starts_with('>')).find_map(|line| later_than(line, now))
}

fn later_than(line: &str, now: DateTime) -> Option<String> {
    let (hour, minute) = (now.hour() as i32, now.minute() as i32);
    heads().iter().find_map(|re| {
        let c = re.captures(line)?;
        let (h, m) = (c["h"].parse::<i8>().ok()?, c["m"].parse::<i8>().ok()?);
        let date = c.name("d").and_then(|d| d.as_str().parse::<Date>().ok());
        let ahead = match date {
            Some(d) => d.at(h, m, 0, 0) > now.date().at(hour as i8, minute as i8, 0, 0),
            // no date: today, unless it is over 12 hours ahead (at 00:06 "23:56" is yesterday)
            None => (1..=720).contains(&(h as i32 * 60 + m as i32 - hour * 60 - minute)),
        };
        let time = match date {
            Some(d) => format!("{d} {h:02}:{m:02}"),
            None => format!("{h:02}:{m:02}"),
        };
        ahead.then(|| {
            format!("{time} is later than now ({hour:02}:{minute:02}): run date in a call of its own, then write the note with the time it printed.")
        })
    })
}
