// The runners' own red errors as error records, for the errors loop to triage like PR Watch's (the maintainer, 2026-10-26:
// "Errors, sorted, and I'm told"): a stop of either runner, an item not queued, a Stuck row. Each is a record of the
// tools lane, whose id holds the error's own key: the same error is one record, however often it is read. Pure: the board's
// data comes in (`Progress::json`, progress/mod.rs). Twin of runner/ts/runnererrors.ts, which is gone.
use super::store::Store;
use jiff::{ToSpan, Zoned};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

static OWN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(stopped|bugs-stopped|failed):").expect("a fixed pattern")); // the stops are told by their runner, a failed test is a test result
static CLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]{2}:[0-9]{2}$").expect("a fixed pattern"));
static FULL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]{4}-[0-9]{2}-[0-9]{2}) ([0-9]{2}:[0-9]{2})$").expect("a fixed pattern")
});

/// The runners' red errors as records: one function reads the board's data
pub struct RunnerErrors;

impl RunnerErrors {
    /// The runner errors on the board now, in the board's order
    pub fn of(data: &Value, now: &Zoned) -> Vec<Value> {
        let mut out: Vec<Value> = [
            Self::stop(&data["runner"], "stopped", "Runner", now),
            Self::stop(&data["bugs"]["runner"], "bugs-stopped", "Bug runner", now),
        ]
        .into_iter()
        .flatten()
        .collect();
        let text = |row: &Value, key: &str| row[key].as_str().unwrap_or("").to_string();
        for n in data["not_applied"].as_array().into_iter().flatten() {
            let (time, words) = (text(n, "time"), text(n, "text"));
            out.push(Self::record(
                &format!("not-queued:{time}:{words}"),
                "error",
                Self::source_of(&text(n, "lane")),
                &words,
                Self::since(&time, now),
            ));
        }
        for x in data["stuck"].as_array().into_iter().flatten() {
            let (key, down) = (text(x, "key"), x["tone"] == "error");
            if OWN.is_match(&key) || (key.starts_with("doctors:") && !down) {
                continue; // a lane out of doctors only when it is down: amber is no alarm
            }
            out.push(Self::record(
                &format!("stuck:{key}"),
                if down { "error" } else { "warning" },
                "Stuck",
                &text(x, "what"),
                Self::since(&text(x, "since"), now),
            ));
        }
        out
    }

    /// A lane's runner
    fn source_of(lane: &str) -> &'static str {
        match lane {
            "bugs" => "Bug runner",
            "testfix" => "Tests runner",
            "refactor" => "Refactor runner",
            _ => "Runner",
        }
    }

    /// Twelve hex digits of the text: two 32-bit FNV-1a runs from different starts, over its UTF-16 units as node counted them
    fn hash(text: &str) -> String {
        let (mut a, mut b) = (0x811c_9dc5_u32, 0x0100_0193_u32);
        for unit in text.encode_utf16() {
            a = (a ^ u32::from(unit)).wrapping_mul(0x0100_0193);
            b = (b ^ u32::from(unit)).wrapping_mul(0x811c_9dc5);
        }
        format!("{a:08x}{b:08x}")[..12].to_string()
    }

    /// "09:15" as today's date, or yesterday's when it is later than now; "2026-10-26 11:05" as ISO; null when neither
    fn since(time: &str, now: &Zoned) -> Value {
        if CLOCK.is_match(time) {
            let day = if time <= now.strftime("%H:%M").to_string().as_str() {
                now.date()
            } else {
                now.date().checked_sub(1.day()).unwrap_or(now.date())
            };
            return json!(format!("{day}T{time}:00"));
        }
        FULL.captures(time).map_or(Value::Null, |full| {
            json!(format!("{}T{}:00", &full[1], &full[2]))
        })
    }

    fn record(
        key: &str,
        severity: &str,
        source: &str,
        message: &str,
        failing_since: Value,
    ) -> Value {
        let id = format!("runner-{}", Self::hash(key));
        json!({"id": id, "severity": severity, "source": source, "message": message, "detail": null, "link": null, "failingSince": failing_since, "firstSeen": key, "count": 1, "lane": "tools"})
    }

    /// A runner's stop as a record: none while it runs, with no stop, or with a calm one (reader/lanes.rs's `calm`: its queue ran
    /// out, or you stopped it)
    fn stop(runner: &Value, tag: &str, source: &str, now: &Zoned) -> Option<Value> {
        let s = runner["stopped"].as_object()?;
        let text = |key: &str| s.get(key).and_then(Value::as_str).unwrap_or("");
        let why = text("why");
        if runner["running"].as_bool() == Some(true)
            || why.contains("the queue is empty")
            || why.starts_with("stopped (STOP")
        {
            return None;
        }
        let key = format!("{tag}:{}:{}", Store::said(s.get("time")), text("item"));
        let why = if why.is_empty() {
            "no reason given"
        } else {
            why
        };
        Some(Self::record(
            &key,
            "error",
            source,
            &format!("stopped: {why}"),
            Self::since(text("time"), now),
        ))
    }
}
