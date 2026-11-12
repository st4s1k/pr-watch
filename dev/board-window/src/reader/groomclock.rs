// The Groom job's clock: when its last model sweep began (state/groom-check.json `daily`, the last daily or weekly sweep, and `full`,
// the last weekly), when the next one is due (its When line in state/sessions.json: jobclock.rs; the groom's own rule, DECISIONS
// changed or a week since the full sweep, follows it as text), the code check's time for the hover, and whether a sweep's tmux
// session runs now. The code check looks at least hourly and at once when the queue changed (cmds/groomcheck). Pure: the file's
// JSON, the line, the clock and the panes come in.
use super::jobclock::{self, event, seen, stamp};
use super::{moment::local, Kept};
use crate::cmds::groomcheck::SWEEP;
use jiff::Zoned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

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

/// The row's last run ("02:32": the last sweep began, "not yet"), next run ("at the next look", "Fri 13 Nov 12:15 · At ... · if DECISIONS changed ...", or "Off") and
/// its hover, from the state file's JSON and the groom's When `line`
pub fn words(state: &Value, line: &str, now: &Zoned) -> (String, String, String) {
    let secs = |k: &str| state[k].as_i64().filter(|s| *s > 0);
    let last = secs("daily").map_or("not yet".to_string(), |d| seen(d, now));
    let next = match jobclock::next_words(line, secs("daily").and_then(stamp), now).as_str() {
        "Off" => "Off".to_string(),
        when => format!("{when} · {}", event("groom")),
    };
    let mut tip = vec!["Code check: every hour, and at once when the queue changes.".to_string()];
    if let Some(at) = secs("at") {
        tip.push(format!("Last code check: {}.", seen(at, now)));
    }
    tip.push(match secs("full") {
        None => "Last weekly sweep: none yet.".into(),
        Some(f) => format!("Last weekly sweep: {}.", seen(f, now)),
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

/// The last sweep as words: "12:32 sweep · moved 0 · folded 1 · 2.42 M units". It reads the newest queue.log line
/// "groom: <n> to later · …" and the "groom session: READY" line before it (its units). None when the log has no such line.
pub fn sweep(log: &str, now: &Zoned) -> Option<String> {
    let lines: Vec<&str> = log.lines().collect();
    let at = lines.iter().rposition(|l| l.contains("groom: ") && l.contains(" to later"))?;
    let line = lines[at];
    let parts: Vec<&str> = line.split(" · ").collect();
    let first = parts[0].split("groom: ").nth(1).unwrap_or_default();
    let parts: Vec<&str> = std::iter::once(first).chain(parts[1..].iter().copied()).collect();
    let moved: u32 = ["to later", "to queued", "deleted", "cut"].iter().map(|w| count(&parts, w)).sum();
    let folded = count(&parts, "folded");
    let units = lines[..at]
        .iter()
        .rev()
        .find(|l| l.contains("groom session: READY"))
        .and_then(|l| l.split(" M units").next()?.rsplit(' ').next())
        .map(|u| format!(" · {u} M units"))
        .unwrap_or_default();
    let when = line.get(..16).and_then(local).map_or(String::new(), |t| seen(t.timestamp().as_second(), now));
    Some(format!("{when} sweep · moved {moved} · folded {folded}{units}"))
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
    let line = jobclock::line_in(&kept.read(&tools.join("state/sessions.json")).unwrap_or_default(), "groom");
    let (mut last, next, tip) = words(&state, &line, now);
    let log = kept.read(&tools.join("state/queue.log")).unwrap_or_default();
    last = sweep(&log, now).unwrap_or(last);
    JobClock { last, next, tip, running, why: None }
}
