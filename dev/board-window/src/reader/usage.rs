// The usage fields that files alone give (gate.json, gate-held.json, usage-calibration.json): the gate's points, gap and
// resume, whether a wait holds, and the M units in 1 % of the week and of the 5-hour window. The twin of the same fields in
// devboard/hooks/reader/usage.ts; the numbers of run-queue.sh usage's line come from usageline.rs, the kept line.
use super::{number, record, usageline, Kept};
use serde_json::{json, Map, Value};
use std::path::Path;

/// The resume line's gap when gate.json says none
const GAP: f64 = 5.0;

/// A stamp as a moment: with a zone as it says, else in this Mac's zone
fn moment(text: &str) -> Option<jiff::Timestamp> {
    let t = text.trim().replace(' ', "T");
    t.parse::<jiff::Timestamp>().ok().or_else(|| {
        let at = t.parse::<jiff::civil::DateTime>().ok()?;
        Some(at.to_zoned(jiff::tz::TimeZone::system()).ok()?.timestamp())
    })
}

/// M units in 1 % of the week or the window, none when not calibrated
fn unit(cal: &Map<String, Value>, key: &str) -> Option<Value> {
    let per = cal.get(key)?.as_f64().filter(|p| *p > 0.0)?;
    Some(number(per / 1e6))
}

/// Puts the file-only fields into node's `usage` (nothing when node gave none)
pub fn overlay(kept: &mut Kept, tools: &Path, usage: &mut Value) {
    let Some(usage) = usage.as_object_mut() else {
        return;
    };
    let line = kept.read(&tools.join("state/.progress-usage")).unwrap_or_default();
    if let Some(fields) = line.lines().nth(1).and_then(usageline::fields) {
        usage.remove("week_used");
        usage.extend(fields);
    }
    let rule = record(kept.json(&tools.join("state/gate.json")).as_ref());
    let points = rule.get("points").and_then(Value::as_f64).unwrap_or(0.0);
    let gap = rule.get("gap").and_then(Value::as_f64).filter(|g| *g >= 0.0);
    let held = kept.json(&tools.join("state/gate-held.json"));
    let reset = record(held.as_ref())
        .get("week_reset")
        .and_then(Value::as_str)
        .and_then(moment);
    usage.insert("gate_points".into(), number(points));
    usage.insert("gate_gap".into(), number(gap.unwrap_or(GAP)));
    usage.insert("gate_resume".into(), json!(rule.get("resume") != Some(&json!(false))));
    usage.insert(
        "gate_held".into(),
        json!(reset.is_some_and(|r| r > jiff::Timestamp::now())),
    );
    let cal = record(kept.json(&tools.join("usage/usage-calibration.json")).as_ref());
    for (field, key) in [("week_unit", "week_per_pct"), ("window_unit", "window_per_pct")] {
        match unit(&cal, key) {
            Some(u) => usage.insert(field.into(), u),
            None => usage.remove(field),
        };
    }
}
