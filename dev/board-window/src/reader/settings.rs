// The runners' session settings (state/sessions.json) and the API credit (state/api-credit.json), each part checked:
// what is not right is its default. Twins of devboard/hooks/reader/sessionsettings.ts and apicredit.ts.
use super::{number, record, Kept};
use serde_json::{json, Map, Value};
use std::path::Path;

/// The runners' keys in the settings and the id each goes by in sessions.json
const LANES: [(&str, &str); 5] = [
    ("", "app"),
    ("bugs", "bugs"),
    ("testfix", "tests"),
    ("tools", "tools"),
    ("rust", "rust"),
];
const EFFORTS: [&str; 7] = [
    "default", "by-size", "low", "medium", "high", "xhigh", "max",
];
/// The efforts a size can take, and what each takes till set: medium for an S item, high for a larger one
const SIZE_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const BY_SIZE: [(&str, &str); 4] = [("S", "medium"), ("M", "high"), ("L", "high"), ("XL", "high")];
const SOURCES: [&str; 3] = ["subscription", "api", "antigravity"];

/// A /config name: no space, nothing a shell would read
fn model_ok(m: &str) -> bool {
    (1..=40).contains(&m.len())
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._[]-".contains(c))
}

fn stage(got: Option<&Value>, model: &str) -> Value {
    let one = record(got);
    let m = one
        .get("model")
        .and_then(Value::as_str)
        .filter(|m| model_ok(m))
        .unwrap_or(model);
    let e = one
        .get("effort")
        .and_then(Value::as_str)
        .filter(|e| EFFORTS.contains(e))
        .unwrap_or("by-size");
    json!({"model": m, "effort": e})
}

fn lane(got: &Map<String, Value>) -> Value {
    let source = match got.get("source").and_then(Value::as_str) {
        Some(s) if SOURCES.contains(&s) => s,
        // a stored cloud, or cloud: true from before the sources: the cloud left the sources (2026-10-30)
        Some("cloud") => "subscription",
        _ if got.get("cloud") == Some(&json!(true)) => "subscription",
        _ => "api",
    };
    let workflows = got.get("workflows") == Some(&json!(true));
    if !got.contains_key("plan")
        && !got.contains_key("build")
        && (got.contains_key("model") || got.contains_key("effort"))
    {
        // from before the split: a plan on Opus and a build on its model ("default" is Sonnet), both by size
        let model = got.get("model").filter(|m| *m != "default");
        let build = stage(
            Some(&json!({"model": model, "effort": "by-size"})),
            "sonnet",
        );
        return json!({"plan": stage(None, "opus"), "build": build, "workflows": workflows, "source": source});
    }
    json!({"plan": stage(got.get("plan"), "opus"), "build": stage(got.get("build"), "sonnet"), "workflows": workflows, "source": source})
}

pub fn settings(kept: &mut Kept, state: &Path) -> Value {
    let all = record(kept.json(&state.join("sessions.json")).as_ref());
    let mut out = Map::new();
    for (name, id) in LANES {
        let got = record(all.get(id).or_else(|| all.get(name)));
        out.insert(name.into(), lane(&got));
    }
    Value::Object(out)
}

/// What each item size takes, By size: sessions.json's top-level bySize, each size checked, a missing or bad one its
/// default (twin of sessionsettings.ts `bySizeFrom`)
pub fn by_size(kept: &mut Kept, state: &Path) -> Value {
    let all = record(kept.json(&state.join("sessions.json")).as_ref());
    let got = record(all.get("bySize"));
    let one = |(size, default): &(&str, &str)| {
        let effort = got
            .get(*size)
            .and_then(Value::as_str)
            .filter(|e| SIZE_EFFORTS.contains(e))
            .unwrap_or(default);
        ((*size).to_string(), json!(effort))
    };
    Value::Object(BY_SIZE.iter().map(one).collect())
}

/// The API credit line; None when the file is missing
pub fn credit(kept: &mut Kept, state: &Path) -> Option<Value> {
    let json = kept.json(&state.join("api-credit.json"))?;
    let o = record(Some(&json));
    let num = |v: Option<&Value>| {
        v.and_then(Value::as_f64)
            .filter(|n| *n >= 0.0)
            .unwrap_or(0.0)
    };
    let local = |t: &str| t.parse::<jiff::Timestamp>().ok();
    let used_up = o
        .get("used_up_at")
        .and_then(Value::as_str)
        .and_then(local)
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%H:%M")
                .to_string()
        })
        .unwrap_or_default();
    let sessions: Vec<Value> = o
        .get("sessions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let s = record(Some(e));
            let at = local(s.get("at")?.as_str()?)?;
            let usd = s.get("usd")?.as_f64().filter(|n| *n >= 0.0)?;
            Some(json!({"at": at.as_millisecond(), "usd": number(usd)}))
        })
        .collect();
    Some(json!({"spent": number(num(o.get("spent"))), "used_up": used_up, "sessions": sessions}))
}
