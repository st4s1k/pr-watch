// A job's clock: when the groom's code check last ran, when it runs next, and the model sweeps' times for the hover; and
// whether a sweep's tmux session runs now. state/groom-check.json holds `at` (the last code check), `daily` and `full` (the
// last daily and weekly sweep), seconds since 1970. The rules are the watchdog's (cmds/groomcheck: `tick` looks at least
// hourly and at once when the queue changed; a daily sweep needs a day, a weekly one a week). Pure: the file's JSON, the
// clock and the panes come in.
use super::{moment::local, Kept};
use crate::cmds::groomcheck::SWEEP;
use jiff::{tz::TimeZone, Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

const HOUR: i64 = 3600;
pub(crate) const DAY: i64 = 24 * HOUR;

/// A job's clock words (last run, next run and hover), whether a sweep session runs now, and why it could not be read
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct JobClock {
    pub last: String,
    pub next: String,
    pub tip: String,
    pub running: bool,
    #[serde(default)]
    pub why: Option<String>,
}

/// A time ahead of `now` in words: "03:32" today, else "Mon 9 Nov 08:00"
pub(crate) fn ahead(at: i64, now: &Zoned) -> String {
    let t = Timestamp::from_second(at).unwrap_or_default().to_zoned(TimeZone::system());
    let hm = t.strftime("%H:%M");
    if t.date() == now.date() { hm.to_string() } else { format!("{} {hm}", t.strftime("%a %-d %b")) }
}

/// "from <when>", or "now" once the time is past
pub(crate) fn from(at: i64, now: &Zoned) -> String {
    if at <= now.timestamp().as_second() { "now".into() } else { format!("from {}", ahead(at, now)) }
}

pub(crate) fn seen(at: i64, now: &Zoned) -> String {
    super::when::said(Timestamp::from_second(at).unwrap_or_default(), now)
}

/// The row's last run ("02:32", "not yet"), next run ("≤03:32", "at the next look") and its hover, from the state file's JSON
pub fn words(state: &Value, now: &Zoned) -> (String, String, String) {
    let secs = |k: &str| state[k].as_i64().filter(|s| *s > 0);
    let (last, next) = match secs("at") {
        None => ("not yet".to_string(), "at the next look".to_string()),
        Some(at) if at + HOUR > now.timestamp().as_second() => (seen(at, now), format!("≤{}", ahead(at + HOUR, now))),
        Some(at) => (seen(at, now), "at the next look".to_string()),
    };
    let mut tip = vec![];
    if state["sweeps_off"] == true {
        tip.push("Model sweeps are off (groom-check sweep on turns them on).".to_string());
    }
    tip.push("Code check: every hour, and at once when the queue changes.".to_string());
    tip.push(match secs("daily") {
        None => "Last daily sweep: none yet.".into(),
        Some(d) => format!("Last daily sweep: {}.", seen(d, now)),
    });
    tip.push(match secs("daily") {
        None => "Next daily: now, if DECISIONS gained a title or a flag is new.".into(),
        Some(d) => format!("Next daily: {}, if DECISIONS gained a title or a flag is new.", from(d + DAY, now)),
    });
    tip.push(match secs("full") {
        None => "Weekly sweep: none yet, due at the next look.".into(),
        Some(f) => format!("Last weekly sweep: {}. Next weekly: {}.", seen(f, now), from(f + 7 * DAY, now)),
    });
    (last, next, tip.join("\n"))
}

/// The leading number of the last part that reads "<n> <word>", e.g. `count(parts, "deleted")`; 0 when none
fn count(parts: &[&str], word: &str) -> u32 {
    parts
        .iter()
        .rev()
        .find_map(|p| {
            let (n, rest) = p.split_once(' ')?;
            rest.starts_with(word).then(|| n.parse().ok()).flatten()
        })
        .unwrap_or(0)
}

/// The last sweep as words: "12:32 sweep · moved 0 · asked 2 new · 2.42 M units". It reads the newest queue.log line
/// "groom: <n> to later · …", the "groom session: READY" line before it (its units) and `asks` of groom.json that
/// `check`'s flagged list does not hold. None when the log has no such line.
pub fn sweep(log: &str, asks: &Value, check: &Value, now: &Zoned) -> Option<String> {
    let lines: Vec<&str> = log.lines().collect();
    let at = lines.iter().rposition(|l| l.contains("groom: ") && l.contains(" to later"))?;
    let line = lines[at];
    let parts: Vec<&str> = line.split(" · ").collect();
    let first = parts[0].split("groom: ").nth(1).unwrap_or_default();
    let parts: Vec<&str> = std::iter::once(first).chain(parts[1..].iter().copied()).collect();
    let upto = parts.iter().position(|p| p.split_once(' ').is_some_and(|(n, r)| n.parse::<u32>().is_ok() && r.starts_with("asked"))).unwrap_or(parts.len());
    let parts = &parts[..upto]; // a title may hold " · 3 deleted": the real counts come last, before "asked"
    let moved: u32 = ["to later", "to queued", "deleted", "cut"].iter().map(|w| count(parts, w)).sum();
    let flagged: Vec<&str> = check["flagged"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let text = |a: &Value, k: &str| a[k].as_str().unwrap_or_default().to_string();
    let new = asks
        .get("asks")
        .and_then(Value::as_array)
        .map_or(0, |a| a.iter().filter(|a| !flagged.contains(&format!("{}|{}|{}", text(a, "list"), text(a, "title"), text(a, "why")).as_str())).count());
    let units = lines[..at]
        .iter()
        .rev()
        .find(|l| l.contains("groom session: READY"))
        .and_then(|l| l.split(" M units").next()?.rsplit(' ').next())
        .map(|u| format!(" · {u} M units"))
        .unwrap_or_default();
    let when = line.get(..16).and_then(local).map_or(String::new(), |t| seen(t.timestamp().as_second(), now));
    Some(format!("{when} sweep · moved {moved} · asked {new} new{units}"))
}

/// The clock from state/groom-check.json; `panes` are tmux's (session, pid) pairs
pub fn read(kept: &mut Kept, tools: &Path, now: &Zoned, panes: &[(String, String)]) -> JobClock {
    let running = panes.iter().any(|(session, _)| session == SWEEP);
    let text = kept.read(&tools.join("state/groom-check.json"));
    let state = match text.as_deref().map(serde_json::from_str::<Value>) {
        None => Value::Null,
        Some(Ok(v)) => v,
        Some(Err(e)) => {
            return JobClock {
                last: String::new(),
                next: String::new(),
                tip: String::new(),
                running,
                why: Some(format!("state/groom-check.json does not parse: {e}")),
            };
        }
    };
    let (mut last, next, tip) = words(&state, now);
    let json = |kept: &mut Kept, f: &str| kept.read(&tools.join(f)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let (asks, log) = (json(kept, "state/groom.json"), kept.read(&tools.join("state/queue.log")).unwrap_or_default());
    last = sweep(&log, &asks, &state, now).unwrap_or(last);
    JobClock { last, next, tip, running, why: None }
}
