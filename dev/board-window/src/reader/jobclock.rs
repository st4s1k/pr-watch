// The one owner of when a timed job runs (the maintainer, 2026-11-07: "a job needs to have info about when it runs and be
// configurable"; DECISIONS "Background Claude jobs are jobs, not runners"). Each timed job has a cron line in
// state/sessions.json (`<key>.when`, the default below till set; an empty line is Off). A job is due when a time of its line
// passed since it last started, checked at each watchdog look: a time missed while the Mac sleeps runs at the next look, as
// anacron does. The job's own rule then says whether there is work. Pure: the clock and the file's text come in.
use crate::Error;
use croner::Cron;
use jiff::{Timestamp, Zoned};
use serde_json::Value;

pub const DAY: i64 = 24 * 3600; // seconds
pub const WEEK: i64 = 7 * DAY;

/// The jobs that have a cron line, and the line each has till set: today's times
pub const TIMED: [(&str, &str); 4] = [
    ("groom", "15 12 * * *"),
    ("docsweep", "30 13 * * *"),
    ("release", "0 * * * *"),
    ("systems", "40 18 * * *"),
];

/// The rule each job keeps besides its time, as text for the Next run cell (the jobs with no line have only this)
pub const EVENT: [(&str, &str); 7] = [
    ("groom", "if DECISIONS changed, or a week since the full sweep"),
    ("docsweep", "after a release · every page weekly"),
    ("doctor", "on trouble · at most 3 per lane in 12 h"),
    ("triage", "on new errors · one batch per 10 min"),
    ("release", "when main has unreleased changes and the newest tag is 1 h old · waits for the bugs above the mark, then the full suite"),
    ("tests", "in each release cut, before the tag"),
    ("systems", "when crates/ changed"),
];

/// The default line of a timed job; "" for a job with no line
pub fn default_line(key: &str) -> &'static str {
    TIMED.iter().find(|(k, _)| *k == key).map_or("", |(_, line)| line)
}

/// The event rule of a job, "" when it has none
pub fn event(key: &str) -> &'static str {
    EVENT.iter().find(|(k, _)| *k == key).map_or("", |(_, rule)| rule)
}

/// A cron line read: Ok(None) for an empty line (Off), else the schedule, or croner's words for what is wrong
pub fn parse(line: &str) -> Result<Option<Cron>, Error> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(None);
    }
    line.parse::<Cron>().map(Some).map_err(|e| Error::Unread(e.to_string()))
}

/// The cron line of a job from sessions.json's text: its `when`, else its default. A stored line that does not parse reads
/// as Off (Settings shows it red)
pub fn line_in(sessions_json: &str, key: &str) -> String {
    let stored = serde_json::from_str::<Value>(sessions_json).ok().map(|all| all[key]["when"].clone()).filter(|v| !v.is_null());
    match stored.as_ref().map(|v| v.as_str().filter(|line| parse(line).is_ok())) {
        Some(Some(line)) => line.trim().to_string(),
        Some(None) => String::new(), // not a line, or one croner refuses
        None => default_line(key).to_string(),
    }
}

/// The first time of the line after `last`, in `now`'s zone; None when the line is Off or has no time after it
fn after(line: &str, last: Timestamp, now: &Zoned) -> Option<Zoned> {
    let cron = parse(line).ok().flatten()?;
    cron.find_next_occurrence(&last.to_zoned(now.time_zone().clone()), false).ok()
}

/// Whether the job is due at `now`: Off never; never started always; else a time of its line passed since `last`
pub fn due(line: &str, last: Option<Timestamp>, now: &Zoned) -> bool {
    if !matches!(parse(line), Ok(Some(_))) {
        return false;
    }
    match last {
        None => true,
        Some(last) => after(line, last, now).is_some_and(|next| next <= *now),
    }
}

/// The Next run cell: "Off", "at the next look" when due, else the next time and the line in words
pub fn next_words(line: &str, last: Option<Timestamp>, now: &Zoned) -> String {
    let cron = match parse(line) {
        Ok(Some(cron)) => cron,
        _ => return "Off".into(),
    };
    if due(line, last, now) {
        return "at the next look".into();
    }
    match last.and_then(|l| after(line, l, now)) {
        Some(next) => format!("{} · {}", ahead(next.timestamp().as_second(), now), cron.describe()),
        None => cron.describe(),
    }
}

/// A time ahead of `now` in words: "03:32" today, else "Mon 9 Nov 08:00"
pub fn ahead(at: i64, now: &Zoned) -> String {
    let t = Timestamp::from_second(at).unwrap_or_default().to_zoned(now.time_zone().clone());
    let hm = t.strftime("%H:%M");
    if t.date() == now.date() { hm.to_string() } else { format!("{} {hm}", t.strftime("%a %-d %b")) }
}

/// A time past, in words ("02:32", "yesterday 14:41")
pub fn seen(at: i64, now: &Zoned) -> String {
    super::when::said(Timestamp::from_second(at).unwrap_or_default(), now)
}

/// A start time kept in seconds since 1970: None for 0 or less (never)
pub fn stamp(seconds: i64) -> Option<Timestamp> {
    Some(seconds).filter(|s| *s > 0).and_then(|s| Timestamp::from_second(s).ok())
}
