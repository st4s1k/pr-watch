// The pause, each runner's pause and "pause here" and the Stop, from the hold files in state/ (twins of
// devboard/hooks/reader/holds.ts, usage.ts's held, lanePauses and pauseAts, and stop.ts). The files of before the move
// to the ids are read too.
use super::{hm_of, record, Kept};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

const ALL: &str = "all";
/// The runners and the tests job: (id, state name); the runners come first
pub(crate) const PAUSE_ROWS: [(&str, &str); 6] = [
    ("app", "queue"),
    ("bugs", "bugs"),
    ("tests", "testfix"),
    ("tools", "tools"),
    ("rust", "rust"),
    ("suite", "tests"),
];
pub(crate) const RUNNERS: usize = 5;
/// The runners' keys in the read, whose stop the board's Stop makes quiet
const RUNNER_KEYS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "rust"];

/// Who is paused by you: lane id (or "all") → since when
pub type Paused = BTreeMap<String, String>;

pub fn read(kept: &mut Kept, state: &Path) -> Paused {
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let mut paused = Paused::new();
    let mut text = |name: &str| kept.read(&state.join(name));
    for (k, v) in record(
        text("holds.json")
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .as_ref()
            .and_then(|j| j.get("paused")),
    ) {
        if let Some(v) = v.as_str() {
            paused.insert(k, v.to_string());
        }
    }
    if let Some(t) = text("PAUSED") {
        paused.entry(ALL.into()).or_insert(t.trim().into());
    }
    for (id, name) in PAUSE_ROWS {
        if let Some(t) = text(&format!("PAUSED-{}", if moved { id } else { name })) {
            paused.entry(id.into()).or_insert(t.trim().into());
        }
    }
    paused
}

/// "HH:MM" of this Mac's time now
pub(crate) fn now_hm() -> String {
    jiff::Zoned::now().strftime("%H:%M").to_string()
}

fn since(stamp: &str) -> String {
    Some(hm_of(stamp))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(now_hm)
}

/// A time as the runners write it ("2026-10-30T06:18:44", with a zone or without), None when it is none
pub(crate) fn iso(text: &str) -> Option<jiff::Timestamp> {
    let s = text.trim().replace(' ', "T");
    if let Ok(t) = s.parse::<jiff::Timestamp>() {
        return Some(t);
    }
    let s = if s.len() == 16 { format!("{s}:00") } else { s };
    s.parse::<jiff::civil::DateTime>()
        .ok()?
        .to_zoned(jiff::tz::TimeZone::system())
        .ok()
        .map(|z| z.timestamp())
}

/// The runners' pause: by you, or by the health check (a health.json younger than 5 min that is not green); null when neither
pub fn pause(kept: &mut Kept, state: &Path, paused: &Paused) -> Value {
    let h = record(kept.json(&state.join("health.json")).as_ref());
    let fresh = h
        .get("at")
        .and_then(Value::as_str)
        .and_then(iso)
        .is_some_and(|at| (jiff::Timestamp::now() - at).get_seconds() < 300);
    let red: Vec<String> = match (
        fresh
            && h.get("green")
                .is_none_or(|g| g.is_null() || g == &json!(false) || g == &json!(0)),
        h.get("failing"),
    ) {
        (true, Some(Value::Array(f))) => f
            .iter()
            .map(|x| x.as_str().map_or(x.to_string(), String::from))
            .collect(),
        _ => vec![],
    };
    if let Some(at) = paused.get(ALL) {
        return json!({"by": "you", "since": since(at), "waiting_for": red});
    }
    if red.is_empty() {
        return Value::Null;
    }
    let red_since = h.get("red_since").and_then(Value::as_str).unwrap_or("");
    json!({"by": "network", "since": hm_of(red_since), "waiting_for": red})
}

/// Each runner and the tests job paused on its own: its state name → since when
pub fn lane_pauses(paused: &Paused) -> Value {
    let mut out = Map::new();
    for (id, name) in PAUSE_ROWS {
        if let Some(at) = paused.get(id) {
            out.insert(name.into(), json!(since(at)));
        }
    }
    Value::Object(out)
}

/// Each runner's "pause here": the title it waits before (its lane file's mark, else the file of before)
pub fn pause_at(kept: &mut Kept, state: &Path) -> Value {
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let mut out = Map::new();
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        let file = format!("lane-{}.json", if moved { id } else { name });
        let mark = kept.json(&state.join(file)).and_then(|j| {
            j.get("pause-here")
                .and_then(Value::as_str)
                .map(String::from)
        });
        let title = mark
            .filter(|m| !m.is_empty())
            .or_else(|| kept.read(&state.join(format!("PAUSE-AT-{name}"))))
            .unwrap_or_default();
        if !title.trim().is_empty() {
            out.insert((*name).into(), json!(title.trim()));
        }
    }
    Value::Object(out)
}

/// The board's Stop: how, since when, what it waits for, when it ended; null when not stopped
pub fn stop(kept: &mut Kept, state: &Path) -> Value {
    let Some(text) = kept.read(&state.join("STOPPED")) else {
        return Value::Null;
    };
    let lines: Vec<&str> = text.lines().collect();
    let first: Vec<&str> = lines.first().copied().unwrap_or("").split(' ').collect();
    let after = |p: &str| lines.iter().filter_map(|l| l.strip_prefix(p)).last();
    let ended = after("ended ");
    let waits = if ended.is_some() {
        ""
    } else {
        after("waits: ").unwrap_or("")
    };
    json!({"how": if first.last() == Some(&"after") { "after" } else { "now" }, "since": hm_of(first[0]),
        "waits": waits, "ended": ended.map(hm_of).unwrap_or_default()})
}

/// Stopped by you: no runner's own stop is an alarm, and one that ended says "off"
pub fn quiet(read: &mut Map<String, Value>) {
    for key in RUNNER_KEYS {
        let runner = if key == "runner" {
            read.get_mut("runner")
        } else {
            read.get_mut(key).and_then(|b| b.get_mut("runner"))
        };
        let Some(Value::Object(r)) = runner else {
            continue;
        };
        r.insert("stopped".into(), Value::Null);
        if r.get("state") == Some(&json!("stopped")) {
            r.insert("state".into(), json!("off"));
        }
    }
}
